//! 几种多余或过时的写法，每个都带着修复用的编辑：
//!
//! - C 风格的数组声明：`int a[]`、`String f()[]`（改成 `int[] a`）；
//! - 多余的 `toString()`：单独提示，只有证明安全的情况才批量修复；
//! - 可以换成模式变量的强制转换（见 `pattern_vars`）；
//! - 可以用 `getOrDefault` / `putIfAbsent` / `computeIfAbsent` 简化的 `Map` 操作（见 `map_api`）；
//! - 可以改成 try-with-resources 的 `try` / `finally`（见 `try_resources`）；
//! - 多余的 `new String(s)` / `new String()`（批量修复需要证明不会改变行为）；
//! - 可以用更直接的 API 写的调用（见 `simplifiable_calls`）；
//! - 裸用的泛型类（见 `raw_types`，只有一部分带修复）；
//! - 几种常见的错误写法（见 `bug_patterns`）。

use base_db::{Db, SourceFile};
use hir::{class_header, InferenceResult, Ty};
use syntax::{
    ast::{self, AstNode},
    SyntaxKind, SyntaxNode, TextRange,
};

use crate::{view::View, Diagnostic, DiagnosticCode, Severity};

/// 一个诊断和修复它的编辑（范围 → 新文本）。
pub struct RedundancyFix {
    pub diagnostic: Diagnostic,
    pub label: &'static str,
    pub edits: Vec<(TextRange, String)>,
    /// Per-edit eligibility for source.fixAll; diagnostic-code exclusions still apply.
    pub safe_for_bulk: bool,
}

fn is_string(db: &dyn Db, ty: Option<&Ty>) -> bool {
    match ty {
        Some(Ty::Class(class, _)) => {
            class_header(db, *class).is_some_and(|d| d.binary_name == "java/lang/String")
        }
        _ => false,
    }
}

/// Declarator-side dimensions, including annotations preceding the first bracket.
fn own_brackets(node: &SyntaxNode) -> Option<TextRange> {
    let mut first = None;
    let mut last = None;
    let mut annotation_start = None;
    let mut open = false;
    for child in node.children_with_tokens() {
        match child.kind() {
            SyntaxKind::L_BRACK if !open => {
                first.get_or_insert(annotation_start.unwrap_or(child.text_range().start()));
                open = true;
            }
            SyntaxKind::R_BRACK if open => {
                last = Some(child.text_range().end());
                open = false;
            }
            // In an incomplete declaration, never move unpaired dimensions.
            SyntaxKind::L_BRACK | SyntaxKind::R_BRACK => return None,
            SyntaxKind::ANNOTATION => {
                annotation_start.get_or_insert(child.text_range().start());
            }
            kind if kind.is_trivia() => {}
            _ => annotation_start = None,
        }
    }
    if open {
        return None;
    }
    Some(TextRange::new(first?, last?))
}

/// 前一个不是空白 / 注释的 token 的结束位置。
fn prev_significant_end(offset: syntax::TextSize, node: &SyntaxNode) -> Option<syntax::TextSize> {
    let mut token = node.token_at_offset(offset).right_biased()?.prev_token();
    while let Some(t) = token {
        if !t.kind().is_trivia() {
            return Some(t.text_range().end());
        }
        token = t.prev_token();
    }
    None
}

fn c_style_array(
    node: &SyntaxNode,
    root: &SyntaxNode,
    text: &str,
    out: &mut Vec<RedundancyFix>,
) -> Option<()> {
    // 大多数声明没有自己的 `[`，先排除
    let brackets = own_brackets(node)?;
    let ty = match node.kind() {
        SyntaxKind::VARIABLE_DECLARATOR => {
            let parent = node.parent()?;
            // `int a, b[];` 改一个类型会影响别的声明，不处理
            let (ty, count) = match parent.kind() {
                SyntaxKind::LOCAL_VAR_DECL => {
                    let decl = ast::LocalVarDecl::cast(parent)?;
                    (decl.ty(), decl.declarators().count())
                }
                SyntaxKind::FIELD_DECL => {
                    let decl = ast::FieldDecl::cast(parent)?;
                    (decl.ty(), decl.declarators().count())
                }
                _ => return None,
            };
            if count != 1 {
                return None;
            }
            ty
        }
        SyntaxKind::PARAM => {
            let param = ast::Param::cast(node.clone())?;
            if param.is_varargs() {
                return None;
            }
            param.ty()
        }
        SyntaxKind::METHOD_DECL => ast::MethodDecl::cast(node.clone())?.return_type(),
        _ => return None,
    }?;
    if ty.syntax().text() == "var" {
        return None;
    }
    let start = prev_significant_end(brackets.start(), root)?;
    let suffix = TextRange::new(start, brackets.end());
    let moved = text[usize::from(suffix.start())..usize::from(suffix.end())].to_owned();

    // JLS 10.2: dimensions after the declarator are the outermost dimensions
    // (the first in source order when all dimensions are moved to the type).
    // Appending after existing type-side dimensions changes annotation positions.
    let mut element = ty;
    while let ast::Type::ArrayType(array) = element {
        element = array.element()?;
    }
    out.push(RedundancyFix {
        safe_for_bulk: true,
        diagnostic: Diagnostic {
            range: brackets,
            message: base_db::trs!(
                "C 风格的数组声明：把 `[]` 写在类型后面",
                "C-style array declaration: put `[]` after the type"
            )
            .to_owned(),
            severity: Severity::Hint,
            code: DiagnosticCode::CStyleArray,
            unused: false,
        },
        label: base_db::trs!("把 `[]` 移到类型后面", "Move `[]` to the type"),
        edits: vec![
            (TextRange::empty(element.syntax().text_range().end()), moved),
            (suffix, String::new()),
        ],
    });
    Some(())
}

/// `.toString()` 的范围（从点号到调用结束）。
fn call_suffix(call: &ast::MethodCall) -> Option<TextRange> {
    let dot = call
        .syntax()
        .children_with_tokens()
        .filter_map(|element| element.into_token())
        .find(|token| token.kind() == SyntaxKind::DOT)?;
    let range = TextRange::new(dot.text_range().start(), call.syntax().text_range().end());
    // Do not delete comments attached to the call.
    (!has_comment(call.syntax(), range)).then_some(range)
}

fn is_to_string_call(expr: &SyntaxNode) -> bool {
    ast::MethodCall::cast(expr.clone()).is_some_and(|c| {
        c.name_ref().is_some_and(|n| n.text() == "toString")
            && c.arg_list().is_some_and(|a| a.args().next().is_none())
    })
}

fn has_comment(node: &SyntaxNode, range: TextRange) -> bool {
    node.descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .any(|token| token.kind().is_comment() && range.contains_range(token.text_range()))
}

fn is_string_literal(expr: &ast::Expr) -> bool {
    matches!(expr, ast::Expr::Literal(lit) if
        matches!(lit.kind(), Some(SyntaxKind::STRING_LITERAL | SyntaxKind::TEXT_BLOCK)))
}

// A small proof, not a guess based on the static type of a nullable reference.
fn definitely_non_null(db: &dyn Db, result: &InferenceResult, expr: &ast::Expr) -> bool {
    match expr {
        ast::Expr::NewExpr(_) | ast::Expr::ThisExpr(_) => true,
        ast::Expr::Literal(_) => is_string_literal(expr),
        ast::Expr::ParenExpr(paren) => paren
            .expr()
            .is_some_and(|inner| definitely_non_null(db, result, &inner)),
        ast::Expr::BinaryExpr(binary) => {
            binary.op_kind() == Some(SyntaxKind::PLUS)
                && is_string(db, result.type_of(expr.syntax().text_range()))
        }
        _ => false,
    }
}

// String is final. These immediate, argument-free primitive value reads cannot
// observe the identity of the removed String object or let it escape.
fn string_value_only_consumer(node: &SyntaxNode) -> bool {
    let mut receiver = node.clone();
    while let Some(parent) = receiver.parent() {
        if parent.kind() == SyntaxKind::PAREN_EXPR {
            receiver = parent;
            continue;
        }
        let Some(call) = ast::MethodCall::cast(parent) else {
            return false;
        };
        return call
            .receiver()
            .is_some_and(|expr| expr.syntax() == &receiver)
            && call
                .name_ref()
                .is_some_and(|name| name.text() == "length" || name.text() == "isEmpty")
            && call
                .arg_list()
                .is_some_and(|args| args.args().next().is_none());
    }
    false
}

// Removing a call from a statement-expression position must leave another
// statement expression, not e.g. a name, literal or parenthesized expression.
fn statement_expression_context(node: &SyntaxNode) -> bool {
    node.parent().is_some_and(|parent| {
        matches!(
            parent.kind(),
            SyntaxKind::EXPR_STMT | SyntaxKind::FOR_INIT | SyntaxKind::FOR_UPDATE
        )
    })
}

fn is_statement_expression(expr: &ast::Expr) -> bool {
    matches!(
        expr,
        ast::Expr::AssignExpr(_)
            | ast::Expr::PostfixExpr(_)
            | ast::Expr::MethodCall(_)
            | ast::Expr::NewExpr(_)
    ) || matches!(expr, ast::Expr::UnaryExpr(unary) if
            matches!(unary.op_token().map(|token| token.kind()), Some(SyntaxKind::PLUS_PLUS | SyntaxKind::MINUS_MINUS)))
}

// An otherwise redundant call can stop a string concatenation from becoming
// a compile-time constant; removing it may change the concatenation's identity.
fn folds_string_concat(db: &dyn Db, result: &InferenceResult, node: &SyntaxNode) -> bool {
    let mut child = node.clone();
    while let Some(parent) = child.parent() {
        if matches!(
            parent.kind(),
            SyntaxKind::PAREN_EXPR | SyntaxKind::CAST_EXPR | SyntaxKind::CONDITIONAL_EXPR
        ) {
            child = parent;
            continue;
        }
        let Some(binary) = ast::BinaryExpr::cast(parent) else {
            return false;
        };
        if binary.op_kind() != Some(SyntaxKind::PLUS) {
            return false;
        }
        let other = match (binary.lhs(), binary.rhs()) {
            (Some(lhs), Some(rhs)) if lhs.syntax() == &child => rhs,
            (Some(lhs), Some(rhs)) if rhs.syntax() == &child => lhs,
            _ => return false,
        };
        return hir::expr_constant(db, result, other.syntax()).is_some();
    }
    false
}

fn redundant_to_string(
    db: &dyn Db,
    result: &InferenceResult,
    call: &ast::MethodCall,
    out: &mut Vec<RedundancyFix>,
) -> Option<()> {
    if !is_to_string_call(call.syntax()) || call.type_arg_list().is_some() {
        return None;
    }
    let receiver = call.receiver()?;
    if matches!(receiver, ast::Expr::SuperExpr(_))
        || (statement_expression_context(call.syntax()) && !is_statement_expression(&receiver))
    {
        return None;
    }
    let receiver_ty = result.type_of(receiver.syntax().text_range())?;
    if !matches!(receiver_ty, Ty::Class(..) | Ty::TypeParam(_)) {
        return None;
    }
    let non_null = definitely_non_null(db, result, &receiver);
    let safe_for_bulk = if is_string(db, Some(receiver_ty)) {
        if hir::expr_constant(db, result, receiver.syntax()).is_some()
            && folds_string_concat(db, result, call.syntax())
        {
            return None;
        }
        non_null
            && (matches!(receiver, ast::Expr::NewExpr(_))
                || string_value_only_consumer(call.syntax()))
    } else {
        let binary = ast::BinaryExpr::cast(call.syntax().parent()?)?;
        if binary.op_kind() != Some(SyntaxKind::PLUS) {
            return None;
        }
        let other = match (binary.lhs(), binary.rhs()) {
            (Some(l), Some(r)) if l.syntax() == call.syntax() => r,
            (Some(l), Some(r)) if r.syntax() == call.syntax() => l,
            _ => return None,
        };
        if !is_string(db, result.type_of(other.syntax().text_range()))
            || is_to_string_call(other.syntax())
        {
            return None;
        }
        // The individual action remains available; the automatic edit needs
        // a non-null receiver and no evaluation side effects from the other side.
        non_null && is_string_literal(&other)
    };
    let range = call_suffix(call)?;
    out.push(RedundancyFix {
        safe_for_bulk,
        diagnostic: Diagnostic {
            range,
            message: base_db::trs!("多余的 `toString()` 调用", "Unnecessary `toString()` call")
                .to_owned(),
            severity: Severity::Hint,
            code: DiagnosticCode::RedundantToString,
            unused: true,
        },
        label: base_db::trs!("删除 `toString()`", "Remove `toString()`"),
        edits: vec![(range, String::new())],
    });
    Some(())
}

fn redundant_string_constructor(
    db: &dyn Db,
    result: &InferenceResult,
    new: &ast::NewExpr,
    out: &mut Vec<RedundancyFix>,
) -> Option<()> {
    if new.body().is_some() || new.qualifier().is_some() {
        return None;
    }
    // Field initializers often deliberately use String identity as a sentinel.
    let field_initializer = new
        .syntax()
        .parent()
        .filter(|p| p.kind() == SyntaxKind::VARIABLE_DECLARATOR)
        .and_then(|p| p.parent())
        .is_some_and(|p| p.kind() == SyntaxKind::FIELD_DECL);
    if field_initializer || has_comment(new.syntax(), new.syntax().text_range()) {
        return None;
    }
    let ast::Type::ClassType(ty) = new.ty()? else {
        return None;
    };
    if ty.type_arg_list().is_some() || !is_string(db, result.type_of(new.syntax().text_range())) {
        return None;
    }
    let mut args = new.arg_list()?.args();
    let consumer = string_value_only_consumer(new.syntax());
    let (replacement, safe_for_bulk) = match (args.next(), args.next()) {
        (None, _) => {
            if statement_expression_context(new.syntax())
                || folds_string_concat(db, result, new.syntax())
            {
                return None;
            }
            ("\"\"".to_owned(), consumer)
        }
        (Some(arg), None) if is_string(db, result.type_of(arg.syntax().text_range())) => {
            if (statement_expression_context(new.syntax()) && !is_statement_expression(&arg))
                || (hir::expr_constant(db, result, arg.syntax()).is_some()
                    && folds_string_concat(db, result, new.syntax()))
            {
                return None;
            }
            let safe = consumer && definitely_non_null(db, result, &arg);
            let text = arg.syntax().text().to_string();
            let atomic = matches!(
                arg.syntax().kind(),
                SyntaxKind::LITERAL
                    | SyntaxKind::NAME_EXPR
                    | SyntaxKind::FIELD_ACCESS
                    | SyntaxKind::METHOD_CALL
                    | SyntaxKind::PAREN_EXPR
                    | SyntaxKind::ARRAY_ACCESS
                    | SyntaxKind::THIS_EXPR
            );
            let loose_context = new.syntax().parent().is_none_or(|p| {
                !matches!(
                    p.kind(),
                    SyntaxKind::VARIABLE_DECLARATOR
                        | SyntaxKind::ARG_LIST
                        | SyntaxKind::RETURN_STMT
                        | SyntaxKind::ASSIGN_EXPR
                        | SyntaxKind::PAREN_EXPR
                        | SyntaxKind::EXPR_STMT
                        | SyntaxKind::FOR_INIT
                        | SyntaxKind::FOR_UPDATE
                )
            });
            let replacement = if !atomic && loose_context {
                format!("({text})")
            } else {
                text
            };
            (replacement, safe)
        }
        _ => return None,
    };
    out.push(RedundancyFix {
        safe_for_bulk,
        diagnostic: Diagnostic {
            range: new.syntax().text_range(),
            message: base_db::trs!(
                "多余的 `String` 构造器调用",
                "Redundant `String` constructor call"
            )
            .to_owned(),
            severity: Severity::Hint,
            code: DiagnosticCode::RedundantStringConstructor,
            unused: false,
        },
        label: base_db::trs!("删除构造器调用", "Remove constructor call"),
        edits: vec![(new.syntax().text_range(), replacement)],
    });
    Some(())
}

/// 需要类型信息才能判断的候选节点。
enum Pending {
    ToString(ast::MethodCall),
    StringConstructor(ast::NewExpr),
    PatternVariable(ast::IfStmt),
    MapApi(SyntaxNode, crate::map_api::Candidate),
    TryWithResources(ast::TryStmt),
    SimplifiableCall(ast::MethodCall),
}

pub fn redundancy_fixes(db: &dyn Db, file: SourceFile) -> Vec<RedundancyFix> {
    redundancy_fixes_in(&View::file(db, file))
}

fn redundancy_fixes_in(view: &View<'_>) -> Vec<RedundancyFix> {
    let db = view.db;
    let text = view.text();
    let root = &view.root;
    let level = crate::language_level(db, view.file);
    let patterns = level.is_none_or(|l| l >= 16) && view.file_contains("instanceof");
    let maps = level.is_none_or(|l| l >= 8)
        && (view.file_contains("containsKey") || view.file_contains(".put("));
    let strings = view.file_contains("toString()") || view.file_contains("new String");
    let arrays = view.file_contains("]");
    let resources = level.is_none_or(|l| l >= 7) && view.file_contains("finally");
    // Stream / `List.sort` 的改写要 Java 8；`indexOf` → `contains`、去掉 `String.valueOf` 不受限
    let java8 = level.is_none_or(|l| l >= 8);
    let calls = crate::simplifiable_calls::may_have_candidates(view, java8);
    let mut out = Vec::new();
    // 一次遍历：语法上就能判断的直接处理，其余的先收集起来
    let mut pending = Vec::new();
    let mut raw_candidates = Vec::new();
    for node in view.nodes() {
        match node.kind() {
            SyntaxKind::CLASS_TYPE if level.is_none_or(|l| l >= 5) => {
                if crate::raw_types::is_candidate(&node) {
                    raw_candidates.push(node);
                }
            }
            SyntaxKind::VARIABLE_DECLARATOR | SyntaxKind::PARAM | SyntaxKind::METHOD_DECL
                if arrays =>
            {
                c_style_array(&node, root, text, &mut out);
            }
            SyntaxKind::METHOD_CALL if strings && is_to_string_call(&node) => {
                pending.extend(ast::MethodCall::cast(node).map(Pending::ToString));
            }
            SyntaxKind::METHOD_CALL if calls => {
                pending.extend(
                    ast::MethodCall::cast(node)
                        .filter(|call| crate::simplifiable_calls::is_candidate(call, java8))
                        .map(Pending::SimplifiableCall),
                );
            }
            SyntaxKind::NEW_EXPR if strings => {
                let Some(new) = ast::NewExpr::cast(node) else {
                    continue;
                };
                let named_string = matches!(
                    new.ty(),
                    Some(ast::Type::ClassType(t)) if t.name_ref().is_some_and(|n| n.text() == "String")
                );
                if named_string {
                    pending.push(Pending::StringConstructor(new));
                }
            }
            SyntaxKind::TRY_STMT if resources => {
                if let Some(try_stmt) =
                    ast::TryStmt::cast(node).filter(crate::try_resources::is_candidate)
                {
                    pending.push(Pending::TryWithResources(try_stmt));
                }
            }
            SyntaxKind::IF_STMT | SyntaxKind::CONDITIONAL_EXPR => {
                if patterns {
                    if let Some(if_stmt) =
                        ast::IfStmt::cast(node.clone()).filter(crate::pattern_vars::is_candidate)
                    {
                        pending.push(Pending::PatternVariable(if_stmt));
                    }
                }
                if maps {
                    if let Some(candidate) = crate::map_api::candidate(&node) {
                        pending.push(Pending::MapApi(node, candidate));
                    }
                }
            }
            _ => {}
        }
    }
    crate::timing::timed("bug_patterns::check", || {
        crate::bug_patterns::check(view, &mut out)
    });
    let mut raw_cache = crate::raw_types::Cache::default();
    for node in &raw_candidates {
        crate::raw_types::check(view, node, &mut raw_cache, &mut out);
    }
    if pending.is_empty() {
        return out;
    }
    for item in pending {
        let node = match &item {
            Pending::ToString(call) => call.syntax().clone(),
            Pending::StringConstructor(new) => new.syntax().clone(),
            Pending::PatternVariable(if_stmt) => if_stmt.syntax().clone(),
            Pending::MapApi(node, _) => node.clone(),
            Pending::TryWithResources(try_stmt) => try_stmt.syntax().clone(),
            Pending::SimplifiableCall(call) => call.syntax().clone(),
        };
        let Some(body) = view.body_of(&node) else {
            continue;
        };
        let result = view.infer(body);
        match item {
            Pending::ToString(call) => {
                redundant_to_string(db, &result, &call, &mut out);
            }
            Pending::StringConstructor(new) => {
                redundant_string_constructor(db, &result, &new, &mut out);
            }
            Pending::PatternVariable(if_stmt) => {
                crate::pattern_vars::check(text, &result, &if_stmt, &mut out);
            }
            Pending::TryWithResources(try_stmt) => {
                crate::try_resources::check(db, view.platform, text, &result, &try_stmt, &mut out);
            }
            Pending::SimplifiableCall(call) => {
                crate::simplifiable_calls::check(db, view.platform, &result, &call, &mut out);
            }
            Pending::MapApi(node, candidate) => {
                let Some(body_node) = view.body_node(body) else {
                    continue;
                };
                crate::map_api::check(
                    db,
                    view.platform,
                    &result,
                    &body_node,
                    &node,
                    candidate,
                    text,
                    &mut out,
                );
            }
        }
    }
    out
}

pub(crate) fn redundancies(view: &View<'_>, out: &mut Vec<Diagnostic>) {
    out.extend(redundancy_fixes_in(view).into_iter().map(|f| f.diagnostic));
}
