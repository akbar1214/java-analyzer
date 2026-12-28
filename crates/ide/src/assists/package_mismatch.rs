//! `package-mismatch` 的快速修复：把包声明改成目录对应的包，或把文件移到声明的包。
//!
//! 和 IDEA 一样，两个方向都提供：声明是错的就改声明，文件放错了就移动文件。
//! 移动文件是 `WorkspaceEdit` 里的 `RenameFile`，只在客户端支持资源操作时由 LSP 层提供。

use ide_db::TextEdit;
use ide_diagnostics::DiagnosticCode;
use syntax::{
    ast::{self, AstNode},
    TextSize,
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
    let mut change = move_to_package_checked(ctx.db, ctx.file_id, expected).ok()?;
    remove_vanished_package_wildcards(ctx, cu, &mut change)?;
    // A shared daemon may see references in other windows. A partial rename would
    // leave them broken; withhold the action instead of exposing their edits.
    if change.edits.is_empty()
        || change
            .edits
            .iter()
            .any(|(file_id, _)| !ctx.window.has_file(ctx.db, *file_id))
    {
        return None;
    }
    Some(change)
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
    if !hir::has_source_modules(ctx.db) || cu.type_decls().next().is_none() {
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
    let graph = hir::module_graph(ctx.db, ctx.platform());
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
    let references =
        ide_db::search::find_references(ctx.db, &hir::Definition::Package(package.as_str().into()));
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
    if cu.package().is_some() || cu.module().is_some() {
        return;
    }
    let Some((_, relative)) = base_db::source_root_package_dir(ctx.db, ctx.file) else {
        return;
    };
    let package = directory_package(&relative);
    if package.is_empty() || !valid_package(&package) {
        return;
    }
    // 只在文件头部提供：包声明要写在第一个声明之前（许可证注释之后）
    let offset = cu
        .syntax()
        .children_with_tokens()
        .find(|element| !element.kind().is_trivia())
        .map_or_else(
            // 只有空白和注释：放在文件开头，在 BOM 之后
            || match cu.syntax().text().char_at(0.into()) {
                Some(bom @ '\u{feff}') => TextSize::of(bom),
                _ => TextSize::from(0),
            },
            |element| element.text_range().start(),
        );
    if ctx.range.start() > offset {
        return;
    }
    out.push(ctx.assist(
        "add_package",
        base_db::tr!(
            "添加包声明 `{package}`",
            "Add package declaration `{package}`"
        ),
        AssistKind::QuickFix,
        vec![TextEdit::insert(offset, format!("package {package};\n\n"))],
    ));
}
