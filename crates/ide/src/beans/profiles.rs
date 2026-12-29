//! Conservative filtering under explicitly configured Spring application profiles.

use base_db::{workspace, Db, FileId, ModuleId};
use hir::{class_data, ClassId, Definition, Semantics};
use syntax::ast::{self, AstNode};

use crate::{
    aop_markers::resolved_annotations,
    endpoints::{annotations, literal_concat},
};

const PROFILE: &str = "org/springframework/context/annotation/Profile";

/// The injection point's application has one effective profile assumption. An
/// imported library's own configuration is not the profile of its consumers.
pub(super) fn application_profiles(
    db: &dyn Db,
    file_id: FileId,
    module: Option<ModuleId>,
) -> Option<Vec<String>> {
    let project = workspace(db).project(db);
    let module = module?;
    let profiles = project
        .modules
        .get(module.0 as usize)?
        .spring_active_profiles
        .as_ref()?;
    let file = base_db::source_file(db, file_id)?;
    let dir = file.dir(db);
    let name = format!("{}.java", file.name(db));
    // A shared source file can be compiled by more than one application; the
    // single FileKind assignment does not establish a unique runtime profile.
    for (index, other) in project.modules.iter().enumerate() {
        if index == module.0 as usize || other.spring_active_profiles.as_ref() == Some(profiles) {
            continue;
        }
        let shared = other
            .source_roots
            .iter()
            .any(|root| base_db::dir_is_within(dir, &base_db::root_dir(&root.path)))
            || other
                .compilations
                .iter()
                .flat_map(|c| &c.sources)
                .any(|root| root.compiled_as(dir, &name).is_some());
        if shared {
            return None;
        }
    }
    Some(profiles.clone())
}

/// A direct @Profile may coexist with a composed profile: Spring treats
/// available profile attributes as alternatives. Only exclude when other
/// annotations are proven not to introduce another condition.
fn no_profile_alternative(
    db: &dyn Db,
    class: ClassId,
    depth: usize,
    seen: &mut Vec<ClassId>,
) -> bool {
    let binary = class.binary_name(db);
    if binary == PROFILE {
        return false;
    }
    if matches!(
        binary.as_str(),
        "java/lang/annotation/Retention"
            | "java/lang/annotation/Target"
            | "java/lang/annotation/Documented"
            | "java/lang/annotation/Inherited"
            | "java/lang/annotation/Repeatable"
            | "java/lang/Deprecated"
            | "org/springframework/stereotype/Component"
            | "org/springframework/stereotype/Service"
            | "org/springframework/stereotype/Repository"
            | "org/springframework/stereotype/Controller"
            | "org/springframework/web/bind/annotation/RestController"
            | "org/springframework/context/annotation/Configuration"
            | "org/springframework/context/annotation/Bean"
            | "org/springframework/context/annotation/Primary"
            | "org/springframework/context/annotation/Lazy"
            | "org/springframework/context/annotation/Scope"
            | "org/springframework/beans/factory/annotation/Qualifier"
            | "org/springframework/beans/factory/annotation/Autowired"
            | "javax/inject/Named"
            | "jakarta/inject/Named"
    ) {
        return true;
    }
    if depth == 0 || seen.contains(&class) {
        return false;
    }
    let Some(source) = Definition::Class(class).source(db) else {
        return false;
    };
    if !matches!(
        base_db::file_entry(db, source.file.file_id(db)).map(|file| file.kind),
        Some(base_db::FileKind::Workspace { .. })
    ) {
        return false;
    }
    let root = base_db::parse(db, source.file).syntax_node();
    let Some(node) = root
        .covering_element(source.full_range)
        .ancestors()
        .find(|node| {
            node.text_range() == source.full_range
                && node.kind() == syntax::SyntaxKind::ANNOTATION_TYPE_DECL
        })
    else {
        return false;
    };
    let resolved = resolved_annotations(db, &Semantics::new(db), source.file, &node);
    if resolved.len() != annotations(&node).len() {
        return false;
    }
    seen.push(class);
    let proof = resolved
        .iter()
        .all(|(meta, _)| no_profile_alternative(db, *meta, depth - 1, seen));
    seen.pop();
    proof
}

/// A direct profile declaration known to be false suppresses the bean. An
/// unsupported declaration, a constant reference, or an unresolved annotation
/// must not remove a candidate. Factory methods also depend on their owner.
pub(super) fn definitely_inactive(db: &dyn Db, def: &Definition, profiles: &[String]) -> bool {
    let Some(source) = def.source(db) else {
        return false;
    };
    // Most beans have no profile annotation. Escaped spellings remain unknown
    // rather than forcing a new semantic lookup for every unmarked bean.
    if !source.file.text(db).contains("Profile") {
        return false;
    }
    let parse = base_db::parse(db, source.file);
    let root = parse.syntax_node();
    let sema = Semantics::new(db);
    let mut nodes = root.covering_element(source.full_range).ancestors();
    let Some(node) = nodes.find(|node| {
        node.text_range() == source.full_range
            && match def {
                Definition::Class(_) => matches!(
                    node.kind(),
                    syntax::SyntaxKind::CLASS_DECL | syntax::SyntaxKind::RECORD_DECL
                ),
                Definition::Method(_) => ast::MethodDecl::can_cast(node.kind()),
                _ => false,
            }
    }) else {
        return false;
    };
    let inactive = |node: &syntax::SyntaxNode| {
        let resolved = resolved_annotations(db, &sema, source.file, node);
        if resolved.len() != annotations(node).len() {
            return false;
        }
        let mut direct = resolved
            .iter()
            .filter(|(class, _)| class.binary_name(db) == PROFILE);
        let Some((_, annotation)) = direct.next() else {
            return false;
        };
        direct.next().is_none()
            && !parse
                .errors()
                .iter()
                .any(|error| annotation.syntax().text_range().contains_range(error.range))
            && match_profile(annotation, profiles) == Some(false)
            && resolved.iter().all(|(class, _)| {
                class.binary_name(db) == PROFILE
                    || no_profile_alternative(db, *class, 8, &mut Vec::new())
            })
    };
    // Spring does not select between overloaded @Bean methods by their
    // individual method-level profiles. Leave that registration uncertain.
    let overload = match def {
        Definition::Method(method) => class_data(db, method.class).is_none_or(|data| {
            data.methods.get(method.idx as usize).is_none_or(|own| {
                data.methods
                    .iter()
                    .filter(|m| m.name == own.name)
                    .take(2)
                    .count()
                    > 1
            })
        }),
        _ => false,
    };
    if !overload && inactive(&node) {
        return true;
    }
    if matches!(def, Definition::Method(_)) {
        if let Some(owner) = node
            .ancestors()
            .skip(1)
            .find(|node| ast::TypeDecl::can_cast(node.kind()))
        {
            return inactive(&owner);
        }
    }
    false
}

fn match_profile(annotation: &ast::Annotation, active: &[String]) -> Option<bool> {
    let args: Vec<_> = annotation.arg_list()?.args().collect();
    let [arg] = args.as_slice() else { return None };
    if arg.name_ref().is_some_and(|name| name.text() != "value") {
        return None;
    }
    let expr = arg.value_expr()?;
    let values = match expr {
        ast::Expr::ArrayInitializer(array) => array
            .exprs()
            .map(|expr| literal_concat(&expr))
            .collect::<Option<Vec<_>>>()?,
        other => vec![literal_concat(&other)?],
    };
    if values.is_empty() {
        return None;
    }
    let mut any = false;
    for value in values {
        any |= evaluate(&value, active)?;
    }
    Some(any)
}

/// Spring disallows '&' and '|' at the same parenthesis level. Evaluate only a
/// bounded, explicit literal grammar; never interpret a malformed expression
/// as a false condition.
fn evaluate(value: &str, active: &[String]) -> Option<bool> {
    if value.len() > 4096 || !value.is_ascii() {
        return None;
    }
    let mut parser = Parser {
        input: value,
        active,
    };
    let result = parser.chain(0)?;
    parser.input.trim().is_empty().then_some(result)
}

struct Parser<'a> {
    input: &'a str,
    active: &'a [String],
}

impl Parser<'_> {
    fn consume(&mut self, token: char) -> bool {
        self.input = self.input.trim_start();
        if let Some(rest) = self.input.strip_prefix(token) {
            self.input = rest;
            true
        } else {
            false
        }
    }

    fn chain(&mut self, depth: usize) -> Option<bool> {
        if depth >= 64 {
            return None;
        }
        let mut value = self.term(depth)?;
        let mut seen = None;
        loop {
            let operator = if self.consume('&') {
                '&'
            } else if self.consume('|') {
                '|'
            } else {
                return Some(value);
            };
            if seen.is_some_and(|previous| previous != operator) {
                return None;
            }
            seen = Some(operator);
            // Deliberately parse both sides even when one is already decisive:
            // an invalid branch must never cause a candidate to disappear.
            let right = self.term(depth)?;
            value = if operator == '&' {
                value && right
            } else {
                value || right
            };
        }
    }

    fn term(&mut self, depth: usize) -> Option<bool> {
        if depth >= 64 {
            return None;
        }
        if self.consume('!') {
            return Some(!self.term(depth + 1)?);
        }
        if self.consume('(') {
            let value = self.chain(depth + 1)?;
            return self.consume(')').then_some(value);
        }
        let end = self
            .input
            .bytes()
            .take_while(|c| {
                c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.' | b'+' | b'@')
            })
            .count();
        if end == 0 {
            return None;
        }
        let name = &self.input[..end];
        self.input = &self.input[end..];
        Some(if self.active.is_empty() {
            name == "default"
        } else {
            self.active.iter().any(|profile| profile == name)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::evaluate;

    #[test]
    fn spring_expression_matching_is_literal_and_fail_closed() {
        let active = vec!["dev".into(), "metrics".into()];
        for (expr, expected) in [
            ("dev", Some(true)),
            ("prod", Some(false)),
            ("dev & !prod", Some(true)),
            ("prod | dev", Some(true)),
            ("!(dev | prod)", Some(false)),
            ("(dev | prod) & metrics", Some(true)),
            ("dev & (prod | metrics)", Some(true)),
            ("!(!dev)", Some(true)),
            ("default", Some(false)),
            ("dev & prod | metrics", None),
            ("dev || metrics", None),
            ("dev &", None),
            ("(dev", None),
            ("dev)", None),
            ("", None),
            ("dev metrics", None),
            ("dev\u{a0}", None),
            ("!dev\u{a0}", None),
            ("dev | (prod &)", None),
        ] {
            assert_eq!(evaluate(expr, &active), expected, "{expr}");
        }
        assert_eq!(evaluate("default", &[]), Some(true));
        assert_eq!(evaluate("!default", &[]), Some(false));
        assert_eq!(evaluate(&"!".repeat(100), &active), None);
    }
}
