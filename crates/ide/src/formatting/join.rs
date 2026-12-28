//! Opt-in joining of complete fitting argument/parameter lists. Only replace
//! whitespace at direct delimiters; comments, literal tokens, and line breaks
//! within individual arguments or parameters never need to be reconstructed.

use ide_db::TextEdit;
use syntax::{SyntaxKind, SyntaxNode, SyntaxToken, TextRange};

use super::{spacing, FormatOptions};

pub(super) fn list_joins(
    text: &str,
    root: &SyntaxNode,
    options: &FormatOptions,
    max: usize,
) -> Vec<TextEdit> {
    let tokens: Vec<_> = root
        .descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| token.kind() != SyntaxKind::WHITESPACE)
        .collect();
    let mut edits = Vec::new();
    let mut previous_line_end = 0;
    // AST preorder tries the outer list first. If it contains a multiline
    // nested list, it is not eligible yet; the inner list may fit on this
    // round and the outer on the next. Avoid joining two spans that share
    // a physical line in one round, since their widths affect one another.
    for list in root.descendants().filter(|node| {
        let owner = node.parent().map(|parent| parent.kind());
        match node.kind() {
            SyntaxKind::ARG_LIST => {
                options.join_call_parameters
                    && matches!(
                        owner,
                        Some(
                            SyntaxKind::METHOD_CALL
                                | SyntaxKind::NEW_EXPR
                                | SyntaxKind::EXPLICIT_CONSTRUCTOR_CALL
                        )
                    )
            }
            SyntaxKind::PARAM_LIST => {
                options.join_method_parameters
                    && matches!(
                        owner,
                        Some(SyntaxKind::METHOD_DECL | SyntaxKind::CONSTRUCTOR_DECL)
                    )
            }
            _ => false,
        }
    }) {
        let first =
            tokens.partition_point(|token| token.text_range().end() <= list.text_range().start());
        let last =
            tokens.partition_point(|token| token.text_range().start() < list.text_range().end());
        let list_tokens = &tokens[first..last];
        let (Some(open), Some(close)) = (list_tokens.first(), list_tokens.last()) else {
            continue;
        };
        if open.kind() != SyntaxKind::L_PAREN
            || close.kind() != SyntaxKind::R_PAREN
            || open.parent().as_ref() != Some(&list)
            || close.parent().as_ref() != Some(&list)
        {
            continue;
        }
        let start = usize::from(open.text_range().start());
        let end = usize::from(close.text_range().end());
        if !text[start..end].contains('\n') {
            continue;
        }
        let line_start = text[..start].rfind('\n').map_or(0, |at| at + 1);
        let mut line_end = text[end..].find('\n').map_or(text.len(), |at| end + at);
        if text[..line_end].ends_with('\r') {
            line_end -= 1;
        }
        if line_start < previous_line_end {
            continue;
        }
        // Joining would move comments on the first/last line as well as
        // inside the list. Keep such lines and every multiline token intact.
        let on_line_first =
            tokens.partition_point(|token| usize::from(token.text_range().end()) <= line_start);
        let on_line_last =
            tokens.partition_point(|token| usize::from(token.text_range().start()) < line_end);
        if tokens[on_line_first..on_line_last].iter().any(|token| {
            token.kind().is_comment()
                || token.kind() == SyntaxKind::TEXT_BLOCK
                || token.text().contains(['\n', '\r'])
        }) {
            continue;
        }
        let Some((candidate, joined)) =
            join_list(text, &list, list_tokens, line_start, line_end, options)
        else {
            continue;
        };
        if !candidate.is_empty() && options.columns(&joined) <= max {
            previous_line_end = line_end;
            edits.extend(candidate);
        }
    }
    edits
}

fn join_list(
    text: &str,
    list: &SyntaxNode,
    tokens: &[SyntaxToken],
    line_start: usize,
    line_end: usize,
    options: &FormatOptions,
) -> Option<(Vec<TextEdit>, String)> {
    let mut edits = Vec::new();
    let mut joined = String::new();
    let mut copied = line_start;
    for pair in tokens.windows(2) {
        let (left, right) = (&pair[0], &pair[1]);
        let gap = TextRange::new(left.text_range().end(), right.text_range().start());
        let start = usize::from(gap.start());
        let end = usize::from(gap.end());
        let old = &text[start..end];
        if !old.contains(['\n', '\r']) {
            continue;
        }
        let direct = |token: &SyntaxToken, a, b| {
            (token.kind() == a || token.kind() == b) && token.parent().as_ref() == Some(list)
        };
        if !direct(left, SyntaxKind::L_PAREN, SyntaxKind::COMMA)
            && !direct(right, SyntaxKind::R_PAREN, SyntaxKind::COMMA)
        {
            return None;
        }
        // One ordinary newline, never a blank line or form feed. A lone CR
        // is not a line boundary recognized by the existing formatter.
        if old.bytes().filter(|b| *b == b'\n').count() != 1
            || old.bytes().filter(|b| *b == b'\r').count() > usize::from(old.contains("\r\n"))
            || !old
                .bytes()
                .all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
        {
            return None;
        }
        let replacement = if spacing(left, right, &options.spacing)? {
            " "
        } else {
            ""
        };
        joined.push_str(&text[copied..start]);
        joined.push_str(replacement);
        copied = end;
        edits.push(TextEdit::replace(gap, replacement));
    }
    joined.push_str(&text[copied..line_end]);
    if joined.contains(['\n', '\r']) {
        return None;
    }
    Some((edits, joined))
}

fn significant_tokens(root: &SyntaxNode) -> impl Iterator<Item = SyntaxToken> + '_ {
    root.descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| token.kind() != SyntaxKind::WHITESPACE)
}

pub(super) fn same_tokens(before: &SyntaxNode, after: &SyntaxNode) -> bool {
    let mut a = significant_tokens(before);
    let mut b = significant_tokens(after);
    loop {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) if x.kind() == y.kind() && x.text() == y.text() => {}
            (None, None) => return true,
            _ => return false,
        }
    }
}
