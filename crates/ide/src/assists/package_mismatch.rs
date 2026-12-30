//! `package-mismatch` 的快速修复：把包声明改成目录对应的包，或把文件移到声明的包。
//!
//! 和 IDEA 一样，两个方向都提供：声明是错的就改声明，文件放错了就移动文件。
//! 移动文件是 `WorkspaceEdit` 里的 `RenameFile`，只在客户端支持资源操作时由 LSP 层提供。

use ide_db::TextEdit;
use ide_diagnostics::DiagnosticCode;
use syntax::{
    ast::{self, AstNode},
    SyntaxKind, TextRange, TextSize,
};

use super::{Assist, AssistCtx, AssistKind};
use crate::{
    move_class::{move_to_package_checked, valid_package},
    move_refactoring::{package_dir, package_rename},
    rename::SourceChange,
};

/// 目录对应的包名：`com/example` → `com.example`，源码根下是空串。
fn directory_package(relative: &str) -> String {
    relative
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join(".")
}

/// 光标处（或选区内）的 `package-mismatch` 诊断。
fn mismatch_at(ctx: &AssistCtx<'_>) -> Option<ide_diagnostics::Diagnostic> {
    ide_diagnostics::cached_diagnostics(ctx.db, ctx.file)
        .iter()
        .find(|diagnostic| {
            diagnostic.code == DiagnosticCode::PackageMismatch
                && (diagnostic.range.contains_inclusive(ctx.range.start())
                    || diagnostic
                        .range
                        .intersect(ctx.range)
                        .is_some_and(|range| !range.is_empty()))
        })
        .cloned()
}

/// 把包声明改成文件目录对应的包；文件就在源码根下时删除包声明（默认包）。
pub(super) fn fix_package_mismatch(ctx: &AssistCtx<'_>, out: &mut Vec<Assist>) {
    let Some(diagnostic) = mismatch_at(ctx) else {
        return;
    };
    let Some((_, relative)) = base_db::source_root_package_dir(ctx.db, ctx.file) else {
        return;
    };
    let Some(cu) = ast::CompilationUnit::cast(ctx.root.clone()) else {
        return;
    };
    let Some(package) = cu.package() else {
        return;
    };
    // 诊断落在包声明上；同一个文件只有一个包声明
    if !diagnostic
        .range
        .contains_range(package.syntax().text_range())
    {
        return;
    }
    let expected = directory_package(&relative);

    let label = if expected.is_empty() {
        base_db::trs!("删除包声明", "Remove package declaration").to_owned()
    } else {
        base_db::tr!(
            "将包声明改为 `{expected}`",
            "Change package to `{expected}`"
        )
    };
    if let Some(change) = checked_package_change(ctx, &cu, &expected) {
        out.push(Assist {
            id: "change_package",
            label,
            kind: AssistKind::QuickFix,
            change,
        });
    }

    // Moving the file does not change Java package membership. Keep this alternative
    // even if the declaration change fails the checked package-move preflight.
    move_file_to_package(ctx, &cu, out);
}

/// Change package membership, without moving the physical file, using the same
/// import/reference rewrite and access checks as the Move dialog.
fn checked_package_change(
    ctx: &AssistCtx<'_>,
    cu: &ast::CompilationUnit,
    expected: &str,
) -> Option<SourceChange> {
    let prefix = expected.replace('.', "/");
    let collision = cu.type_decls().filter_map(|decl| decl.name()).any(|name| {
        let binary = if prefix.is_empty() {
            name.text().to_string()
        } else {
            format!("{prefix}/{}", name.text())
        };
        hir::lookup_class_from(ctx.db, Some(ctx.file), &binary).is_some()
    });
    if collision || !preserves_module_packages(ctx, cu, expected) {
        return None;
    }
    let mut change = move_to_package_checked(ctx.db, ctx.window, ctx.file_id, expected).ok()?;
    remove_vanished_package_wildcards(ctx, cu, &mut change)?;
    (!change.edits.is_empty()).then_some(change)
}

/// Moving the last class out of an exported/opened package can invalidate
/// module-info.java. A named module also cannot contain unnamed-package classes.
/// Check the source descriptor in this exact compilation context; don't rewrite
/// module API declarations as an incidental part of a directory quick fix.
fn preserves_module_packages(
    ctx: &AssistCtx<'_>,
    cu: &ast::CompilationUnit,
    expected: &str,
) -> bool {
    if !hir::has_source_modules(ctx.db, ctx.file) || cu.type_decls().next().is_none() {
        return true;
    }
    let Some(entry) = base_db::file_entry(ctx.db, ctx.file_id) else {
        return true;
    };
    if !matches!(
        entry.kind,
        base_db::FileKind::Workspace {
            module: Some(_),
            ..
        }
    ) {
        return true;
    }
    let graph = hir::module_graph(ctx.db, ctx.file);
    let mut descriptors = graph
        .iter()
        .filter(|info| {
            info.source
                .and_then(|file| base_db::file_entry(ctx.db, file.file_id(ctx.db)))
                .is_some_and(|descriptor| descriptor.kind == entry.kind)
        })
        .peekable();
    if descriptors.peek().is_none() {
        return true;
    }
    if expected.is_empty() {
        return false;
    }
    let Some(package) = cu
        .package()
        .and_then(|decl| decl.name())
        .map(|name| name.segments().join("/"))
    else {
        return false;
    };
    if !descriptors.any(|info| {
        info.exports
            .iter()
            .chain(&info.opens)
            .any(|(name, _)| name.as_str() == package)
    }) {
        return true;
    }
    // Only a class remaining in this module and source-set context establishes
    // the package for its descriptor. A dependency with the same package name
    // does not make an empty export in this module valid.
    hir::package_classes(ctx.db, ctx.platform(), &package)
        .into_iter()
        .filter(|name| name.as_str() != "package-info")
        .any(|name| {
            let binary = format!("{package}/{name}");
            hir::lookup_class_from(ctx.db, Some(ctx.file), &binary)
                .and_then(|class| hir::class_decl_file(ctx.db, class))
                .filter(|file| *file != ctx.file)
                .and_then(|file| base_db::file_entry(ctx.db, file.file_id(ctx.db)))
                .is_some_and(|remaining| remaining.kind == entry.kind)
        })
}

/// If the last class leaves its package, an ordinary wildcard import is no longer
/// legal. Package references include imports with no uses of the moved type, so
/// they must be checked as well as the files edited by the Move refactoring.
fn remove_vanished_package_wildcards(
    ctx: &AssistCtx<'_>,
    cu: &ast::CompilationUnit,
    change: &mut SourceChange,
) -> Option<()> {
    if cu.type_decls().next().is_none() {
        return Some(());
    }
    let package = cu.package()?.name()?.segments().join("/");
    let references = ide_db::search::find_references(
        ctx.db,
        ctx.window,
        &hir::Definition::Package(package.as_str().into()),
    );
    let mut removals = Vec::new();
    for reference in references {
        let file = base_db::source_file(ctx.db, reference.file_id)?;
        let root = base_db::parse(ctx.db, file).syntax_node();
        let Some(import) = root
            .covering_element(reference.range)
            .ancestors()
            .find_map(ast::ImportDecl::cast)
        else {
            continue;
        };
        if import.is_static()
            || !import.is_on_demand()
            || !import
                .name()
                .is_some_and(|name| name.segments().join("/") == package)
        {
            continue;
        }
        let platform = hir::Platform::of_file(ctx.db, file);
        let mut uncertain = false;
        let survives = hir::package_classes(ctx.db, platform, &package)
            .into_iter()
            .any(|name| {
                let binary = format!("{package}/{name}");
                let Some(class) = hir::lookup_class_from(ctx.db, Some(file), &binary) else {
                    return false;
                };
                if hir::class_decl_file(ctx.db, class) != Some(ctx.file) {
                    return true;
                }
                // If another copy exists we cannot tell from the currently
                // selected source type alone what would remain after this move.
                uncertain |= hir::has_copies(ctx.db, platform, &binary);
                false
            });
        if survives {
            continue;
        }
        if uncertain {
            return None;
        }
        removals.push((reference.file_id, import.syntax().text_range()));
    }
    removals.sort_by_key(|(file, range)| (*file, range.start(), range.end()));
    removals.dedup();
    for (file, range) in removals {
        let index = if let Some(index) = change.edits.iter().position(|(id, _)| *id == file) {
            index
        } else {
            change.edits.push((file, Vec::new()));
            change.edits.len() - 1
        };
        let edits = &mut change.edits[index].1;
        let mut replacement = String::new();
        let mut overlap = false;
        edits.retain(|edit| {
            if edit.range.is_empty() && range.contains_inclusive(edit.range.start()) {
                // The explicit import added by Move may have been inserted at
                // this wildcard's boundary. Replace the wildcard with it rather
                // than emitting separate overlapping edits.
                replacement.push_str(&edit.new_text);
                return false;
            }
            overlap |= edit
                .range
                .intersect(range)
                .is_some_and(|intersection| !intersection.is_empty());
            true
        });
        if overlap {
            return None;
        }
        edits.push(TextEdit::replace(range, replacement));
        edits.sort_by_key(|edit| (edit.range.start(), edit.range.end()));
    }
    change.edits.sort_by_key(|(file, _)| *file);
    Some(())
}

/// 把文件移到包声明对应的目录：`WorkspaceEdit` 里的 `RenameFile`。
fn move_file_to_package(ctx: &AssistCtx<'_>, cu: &ast::CompilationUnit, out: &mut Vec<Assist>) {
    let declared = cu
        .package()
        .and_then(|package| package.name())
        .map(|name| name.text())
        .unwrap_or_default();
    let Some(target_dir) = package_dir(ctx.db, ctx.file, &declared) else {
        return;
    };
    let target_dir = target_dir.to_string_lossy().replace('\\', "/");
    let target_dir = target_dir.trim_end_matches('/');
    let current_dir = ctx.file.dir(ctx.db).replace('\\', "/");
    if target_dir == current_dir.trim_end_matches('/') {
        return;
    }
    // 目标目录里已经有同名文件：不覆盖
    let name = ctx.file.name(ctx.db);
    let exists = base_db::workspace(ctx.db)
        .files(ctx.db)
        .iter()
        .any(|(id, entry)| {
            id != ctx.file_id
                && entry.source.name(ctx.db) == name
                && entry
                    .source
                    .dir(ctx.db)
                    .replace('\\', "/")
                    .trim_end_matches('/')
                    == target_dir
        });
    if exists {
        return;
    }
    let Ok(rename) = package_rename(ctx.db, ctx.file, &declared, &declared) else {
        return;
    };
    let label = if declared.is_empty() {
        base_db::trs!("将文件移到源码根目录", "Move file to the source root").to_owned()
    } else {
        base_db::tr!(
            "将文件移到包 `{declared}`",
            "Move file to package `{declared}`"
        )
    };
    out.push(Assist {
        id: "move_to_package",
        label,
        kind: AssistKind::QuickFix,
        change: SourceChange {
            edits: Vec::new(),
            file_renames: vec![(ctx.file_id, rename)],
            file_creates: Vec::new(),
        },
    });
}

/// 文件没有包声明、却在包目录里：补上目录对应的包声明。
pub(super) fn add_package_declaration(ctx: &AssistCtx<'_>, out: &mut Vec<Assist>) {
    let Some(cu) = ast::CompilationUnit::cast(ctx.root.clone()) else {
        return;
    };
    if cu.package().is_some() || cu.module().is_some() || hir::is_compact_source(&cu) {
        return;
    }
    let Some((_, relative)) = base_db::source_root_package_dir(ctx.db, ctx.file) else {
        return;
    };
    let package = directory_package(&relative);
    if package.is_empty() || !valid_package(&package) {
        return;
    }
    // Insert before the first declaration (or its attached documentation), after
    // ordinary license comments and a BOM. A class node's range can include
    // those leading trivia, so its raw start offset is not sufficient here.
    let offset = package_insert_offset(&cu);
    if ctx.range.start() > offset {
        return;
    }
    let label = base_db::tr!(
        "添加包声明 `{package}`",
        "Add package declaration `{package}`"
    );
    let declaration = format!("package {package};\n\n");
    if cu.type_decls().next().is_none() {
        // Empty files have no Java types or clients to update.
        out.push(ctx.assist(
            "add_package",
            label,
            AssistKind::QuickFix,
            vec![TextEdit::insert(offset, declaration)],
        ));
        return;
    }
    if let Some(change) = checked_add_package(ctx, &cu, &package, offset, &declaration) {
        out.push(Assist {
            id: "add_package",
            label,
            kind: AssistKind::QuickFix,
            change,
        });
    }
}

fn package_insert_offset(cu: &ast::CompilationUnit) -> TextSize {
    let mut doc = None;
    let mut markdown = false;
    for token in cu
        .syntax()
        .descendants_with_tokens()
        .filter_map(|it| it.into_token())
    {
        match token.kind() {
            SyntaxKind::DOC_COMMENT => {
                doc = Some(token.text_range().start());
                markdown = false;
            }
            SyntaxKind::LINE_COMMENT
                if token
                    .text()
                    .strip_prefix("///")
                    .is_some_and(|rest| !rest.starts_with('/')) =>
            {
                if !markdown {
                    doc = Some(token.text_range().start());
                }
                markdown = true;
            }
            SyntaxKind::WHITESPACE => {
                markdown &= token.text().matches('\n').count() < 2;
            }
            kind if kind.is_trivia() => markdown = false,
            _ => return doc.unwrap_or(token.text_range().start()),
        }
    }
    // Keep the empty/comment-only file behavior, including its leading BOM.
    match cu.syntax().text().char_at(0.into()) {
        Some(bom @ '\u{feff}') => TextSize::of(bom),
        _ => TextSize::from(0),
    }
}

/// Adding a package is a change of type identity, not just a text insertion.
/// Use checked Move to update known clients but preserve this assist's insertion
/// point after the source header/BOM.
fn checked_add_package(
    ctx: &AssistCtx<'_>,
    cu: &ast::CompilationUnit,
    package: &str,
    offset: TextSize,
    declaration: &str,
) -> Option<SourceChange> {
    let prefix = package.replace('.', "/");
    if cu.type_decls().filter_map(|decl| decl.name()).any(|name| {
        let binary = format!("{prefix}/{}", name.text());
        hir::lookup_class_from(ctx.db, Some(ctx.file), &binary).is_some()
    }) {
        return None;
    }
    // Public types in the unnamed package are not accessible from a named
    // package either. Reject known dependencies on types left behind, even
    // when those types and their referenced members are public.
    for name in cu.syntax().descendants().filter_map(ast::NameRef::cast) {
        let owner = match ctx.sema.classify_name_ref(ctx.file, &name) {
            Some(hir::Definition::Class(class)) => class,
            Some(hir::Definition::Field(field)) => field.class,
            Some(hir::Definition::Method(method)) => method.class,
            _ => continue,
        };
        if hir::class_data(ctx.db, owner).is_some_and(|data| data.package().is_empty())
            && hir::class_decl_file(ctx.db, owner) != Some(ctx.file)
        {
            return None;
        }
    }
    let mut change = move_to_package_checked(ctx.db, ctx.window, ctx.file_id, package).ok()?;
    let (_, edits) = change
        .edits
        .iter_mut()
        .find(|(file, _)| *file == ctx.file_id)?;
    let insert = edits.iter_mut().find(|edit| {
        edit.range == TextRange::empty(TextSize::from(0)) && edit.new_text == declaration
    })?;
    insert.range = TextRange::empty(offset);
    edits.sort_by_key(|edit| (edit.range.start(), edit.range.end()));
    Some(change)
}
