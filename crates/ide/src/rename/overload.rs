//! Prevent a rename from silently rebinding a resolved call to a different
//! same-class overload. Only compare concrete, non-generic, fixed-arity
//! signatures and arguments whose types do not depend on the call target.

use base_db::{Db, WindowScope};
use hir::{Arg, ClassId, Definition, MethodCandidate, MethodId, Semantics, SourceFile, Ty};
use ide_db::search::find_references;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{self, AstNode};

pub(super) fn check(
    db: &dyn Db,
    window: WindowScope,
    family: &[MethodId],
    new_name: &str,
) -> Result<(), String> {
    let members: FxHashSet<_> = family.iter().copied().collect();
    // Search references to each declaration only once, even when there are
    // several potentially competing overloads.
    let mut competing: FxHashMap<MethodId, Vec<MethodId>> = FxHashMap::default();
    for &member in family {
        let Some(data) = hir::class_data(db, member.class) else {
            continue;
        };
        // The usual rename to a completely new name has no overload set to
        // compare; avoid hierarchy and signature work in that case.
        if data.methods_named(new_name).next().is_none()
            || !data.type_params.is_empty()
            || data.outer.is_some()
            || !complete_hierarchy(db, member.class)
            || !simple_signature(db, member)
        {
            continue;
        }
        let sig = hir::method_sig(db, member);
        let Some(flags) = hir::method_flags(db, member) else {
            continue;
        };
        for (idx, method) in data.methods_named(new_name) {
            let other = MethodId {
                class: member.class,
                idx,
            };
            if method.is_constructor
                || members.contains(&other)
                || method.params.len() != sig.params.len()
                || method.flags.is_static() != flags.is_static()
                || !simple_signature(db, other)
            {
                continue;
            }
            competing.entry(member).or_default().push(other);
            competing.entry(other).or_default().push(member);
        }
    }
    let sema = Semantics::new(db);
    for (method, alternatives) in competing {
        for reference in find_references(db, window, &Definition::Method(method)) {
            let Some(file) = base_db::source_file(db, reference.file_id) else {
                continue;
            };
            let root = base_db::parse(db, file).syntax_node();
            let Some(call) = root
                .covering_element(reference.range)
                .ancestors()
                .find_map(ast::MethodCall::cast)
                .filter(|call| {
                    call.name_ref()
                        .is_some_and(|name| name.syntax().text_range() == reference.range)
                })
            else {
                continue;
            };
            if call_would_rebind(db, &sema, file, &call, method, &alternatives) {
                return Err(base_db::tr!(
                    "重命名为 `{new_name}` 会改变已有调用的重载决议",
                    "Renaming to `{new_name}` would change overload resolution at an existing call"
                ));
            }
        }
    }
    Ok(())
}

fn call_would_rebind(
    db: &dyn Db,
    sema: &Semantics<'_>,
    file: SourceFile,
    call: &ast::MethodCall,
    method: MethodId,
    alternatives: &[MethodId],
) -> bool {
    let Some(args) = call.arg_list() else {
        return false;
    };
    if call.type_arg_list().is_some() {
        return false;
    }
    let Some(body) = sema.body_of(file, call.syntax()) else {
        return false;
    };
    // A subtype's members may hide one of these declarations. Limit the
    // proof to calls on the actual declaring class, or its own implicit this.
    let receiver = match call.receiver() {
        Some(receiver) => {
            let ty = standalone(sema, file, &receiver)
                .then(|| sema.type_of_expr(file, &receiver))
                .flatten()
                .and_then(|ty| ty.as_class());
            ty.or_else(|| {
                let name = match receiver {
                    ast::Expr::NameExpr(name) => name.name_ref(),
                    ast::Expr::FieldAccess(field) => field.name_ref(),
                    _ => None,
                }?;
                match sema.classify_name_ref(file, &name)? {
                    Definition::Class(class) => Some(class),
                    _ => None,
                }
            })
        }
        None => Some(body.class()),
    };
    if receiver != Some(method.class) {
        return false;
    }
    let result = sema.infer(body);
    let Some(info) = result.call_info(args.syntax().text_range()) else {
        return false;
    };
    if !info.choice_certain || info.chosen != Some(method) {
        return false;
    }
    let Some(candidate) = info
        .candidates
        .iter()
        .find(|candidate| candidate.id == method && !candidate.raw)
    else {
        return false;
    };
    let typed: Option<Vec<_>> = args
        .args()
        .map(|arg| {
            if !standalone(sema, file, &arg) {
                return None;
            }
            let ty = sema.type_of_expr(file, &arg)?;
            simple_type(db, &ty).then_some(Arg::Ty(ty))
        })
        .collect();
    let Some(typed) = typed else {
        return false;
    };
    let platform = hir::Platform::of_class(db, method.class);
    let receiver_ty = Ty::class(method.class);
    alternatives.iter().any(|&other| {
        let Some(flags) = hir::method_flags(db, other) else {
            return false;
        };
        if !hir::is_accessible_via(db, flags, other.class, Some(body.class()), &receiver_ty) {
            return false;
        }
        // In a pair of applicable concrete signatures, an alternative which
        // wins or ties the original definite winner is enough to prove the
        // call can't keep its previous binding after the rename. The normal
        // resolver handles strict applicability, boxing and specificity.
        let alternative = MethodCandidate {
            id: other,
            subst: candidate.subst.clone(),
            raw: false,
            throws: None,
        };
        hir::resolve_call(
            db,
            platform,
            &[candidate.clone(), alternative],
            &typed,
            &[],
            &[],
        )
        .is_some_and(|resolved| {
            resolved.applicable
                && (resolved.ambiguous.is_some()
                    || (!resolved.tentative && resolved.method != method))
        })
    })
}

fn standalone(sema: &Semantics<'_>, file: SourceFile, expr: &ast::Expr) -> bool {
    match expr {
        ast::Expr::ParenExpr(paren) => paren
            .expr()
            .is_some_and(|expr| standalone(sema, file, &expr)),
        ast::Expr::NameExpr(name) => name
            .name_ref()
            .is_some_and(|name| declared_value(sema, file, expr, &name)),
        ast::Expr::FieldAccess(field) => field
            .name_ref()
            .is_some_and(|name| declared_value(sema, file, expr, &name)),
        ast::Expr::Literal(_)
        | ast::Expr::CastExpr(_)
        | ast::Expr::ThisExpr(_)
        | ast::Expr::ArrayCreationExpr(_) => true,
        // A non-generic, explicitly constructed class has a fixed result type;
        // generic/diamond results are filtered by simple_type below.
        ast::Expr::NewExpr(new) => new.body().is_none() && new.qualifier().is_none(),
        _ => false,
    }
}

/// Do not turn an approximated var, implicit lambda parameter, or a substituted
/// generic field type into a definite overload conflict.
fn declared_value(
    sema: &Semantics<'_>,
    file: SourceFile,
    expr: &ast::Expr,
    name: &ast::NameRef,
) -> bool {
    let db = sema.db;
    match sema.classify_name_ref(file, name) {
        Some(Definition::Field(field)) => {
            sema.type_of_expr(file, expr) == Some(hir::field_ty(db, field))
        }
        Some(def @ Definition::Local(local)) => {
            let result = sema.infer(local.body);
            match result.local(local.id).kind {
                hir::LocalKind::Param => true,
                hir::LocalKind::Local => {
                    let Some(source) = def.source(db) else {
                        return false;
                    };
                    base_db::parse(db, source.file)
                        .syntax_node()
                        .covering_element(source.focus_range)
                        .ancestors()
                        .find_map(ast::LocalVarDecl::cast)
                        .and_then(|decl| decl.ty())
                        .is_some_and(|ty| ty.syntax().text() != "var")
                }
                _ => false,
            }
        }
        _ => false,
    }
}

fn simple_signature(db: &dyn Db, method: MethodId) -> bool {
    let sig = hir::method_sig(db, method);
    sig.n_type_params == 0 && !sig.varargs && sig.params.iter().all(|ty| simple_type(db, ty))
}

fn simple_type(db: &dyn Db, ty: &Ty) -> bool {
    match ty {
        Ty::Primitive(_) | Ty::Null => true,
        Ty::Array(element) => simple_type(db, element),
        Ty::Class(class, args) => {
            args.is_empty()
                && hir::class_header(db, *class).is_some_and(|header| header.type_params.is_empty())
                && complete_hierarchy(db, *class)
        }
        _ => false,
    }
}

fn complete_hierarchy(db: &dyn Db, class: ClassId) -> bool {
    std::iter::once(class)
        .chain(hir::all_supers(db, class).iter().copied())
        .all(|class| {
            hir::class_header(db, class).is_some_and(|header| {
                let count = header.superclass.iter().count() + header.interfaces.len();
                hir::class_supertypes(db, class).len() == count
                    && !hir::has_versioned_copy(db, class)
            })
        })
}
