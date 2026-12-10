//! 命名模块的 `module-info.java` 和源码包声明：
//! `requires` 的模块必须存在并且不能成环，`exports` / `opens` 的包必须有类，
//! `uses` / `provides` 的类型必须存在并且可读，`provides` 的实现必须是能实例化的服务实现，
//! 源码不能声明别的可读模块已经导出的包。

use base_db::{Db, SourceFile};
use hir::{ClassId, ModuleGraph};
use rustc_hash::FxHashSet;
use syntax::{
    ast::{self, AstNode},
    TextRange,
};

use crate::module_access::ModuleAccess;
use crate::{Diagnostic, DiagnosticCode, Severity};

/// `module-info.java` 里的模块声明。
pub(crate) fn module_info_diagnostics(db: &dyn Db, file: SourceFile, out: &mut Vec<Diagnostic>) {
    if hir::item_tree(db, file).module.is_none() {
        return;
    }
    let cu = base_db::parse(db, file).tree();
    let Some(module) = cu.module() else {
        return;
    };
    let Some(body) = module.body() else {
        return;
    };
    let graph = hir::module_graph(db);
    let own = module.name().map(|name| name.text());
    if let Some(own) = &own {
        if !graph.is_empty() {
            for requires in body.requires() {
                let Some(name) = requires.name() else {
                    continue;
                };
                let required = name.text();
                let range = name.syntax().text_range();
                if graph.get(&required).is_none() {
                    out.push(Diagnostic {
                        range,
                        message: base_db::tr!("找不到模块 `{}`", "Module `{}` not found", required),
                        severity: Severity::Error,
                        code: DiagnosticCode::UnresolvedModule,
                        unused: false,
                    });
                } else if reaches(&graph, &required, own) {
                    out.push(Diagnostic {
                        range,
                        message: base_db::tr!(
                            "模块 `{own}` 的依赖成环（经由 `{required}`）",
                            "Cyclic dependence involving `{own}` (via `{required}`)"
                        ),
                        severity: Severity::Error,
                        code: DiagnosticCode::CyclicModuleDependence,
                        unused: false,
                    });
                }
            }
        }
    }
    let index = hir::source_class_index(db);
    let packages = body
        .exports()
        .filter_map(|e| e.name())
        .chain(body.opens().filter_map(|o| o.name()));
    for name in packages {
        let package = name.segments().join("/");
        if hir::package_classes(db, &package)
            .iter()
            .any(|class| index.get(&format!("{package}/{class}")).is_some())
        {
            continue;
        }
        out.push(Diagnostic {
            range: name.syntax().text_range(),
            message: base_db::tr!(
                "包 `{}` 是空的或者不存在",
                "Package `{}` is empty or does not exist",
                name.text()
            ),
            severity: Severity::Error,
            code: DiagnosticCode::UnresolvedModule,
            unused: false,
        });
    }

    let access = ModuleAccess::for_file(db, file, &graph);
    for uses in body.uses() {
        let Some(name) = uses.name() else {
            continue;
        };
        check_service_use(db, file, &graph, access.as_ref(), &name, out);
    }
    for provides in body.provides() {
        check_provides(db, file, &graph, access.as_ref(), &provides, out);
    }
}

/// 源码里的 `package` 声明：包已经在另一个可读模块里导出时，javac 报
/// `package exists in another module`。
pub(crate) fn declared_package_diagnostics(
    db: &dyn Db,
    file: SourceFile,
    out: &mut Vec<Diagnostic>,
) {
    let cu = base_db::parse(db, file).tree();
    let Some(package) = cu.package() else {
        return;
    };
    let Some(name) = package.name() else {
        return;
    };
    let package = name.segments().join("/");
    if package.is_empty() {
        return;
    }
    let graph = hir::module_graph(db);
    if graph.is_empty() {
        return;
    }
    let Some(access) = ModuleAccess::for_file(db, file, &graph) else {
        return;
    };
    let own = access.own();
    for info in graph.iter() {
        if info.name == own || !access.reads(&info.name) {
            continue;
        }
        let exported = info.exports.iter().any(|(exported, targets)| {
            exported == &package
                && (targets.is_empty() || targets.iter().any(|target| target == own))
        });
        if exported {
            out.push(Diagnostic {
                range: name.syntax().text_range(),
                message: base_db::tr!(
                    "包 `{}` 已存在于模块 `{}` 里",
                    "Package `{}` exists in another module: `{}`",
                    package.replace('/', "."),
                    info.name
                ),
                severity: Severity::Error,
                code: DiagnosticCode::SplitPackage,
                unused: false,
            });
            break;
        }
    }
}

/// 从 `from` 沿 `requires` 能不能回到 `target`（自依赖时一步就回到）。
fn reaches(graph: &ModuleGraph, from: &str, target: &str) -> bool {
    let mut stack = vec![from.to_owned()];
    let mut seen: FxHashSet<String> = FxHashSet::default();
    while let Some(current) = stack.pop() {
        if current == target {
            return true;
        }
        if !seen.insert(current.clone()) {
            continue;
        }
        let Some(info) = graph.get(&current) else {
            continue;
        };
        for (required, _) in &info.requires {
            stack.push(required.to_string());
        }
    }
    false
}

/// 解析 `uses` / `provides` 里的类型：优先按文件看得到的副本，找不到时再按全名找
/// （类存在但模块不可读的情况留给可读性检查，而不是报成不存在）。
fn resolve_type(db: &dyn Db, file: SourceFile, name: &ast::QualifiedName) -> Option<ClassId> {
    let segments = name.segments();
    hir::resolve_qualified_class_visible(db, file, &segments)
        .or_else(|| hir::resolve_qualified_class(db, &segments))
}

fn unresolved_type(name: &ast::QualifiedName, out: &mut Vec<Diagnostic>) {
    out.push(Diagnostic {
        range: name.syntax().text_range(),
        message: base_db::tr!("无法解析类型 `{}`", "Cannot resolve type `{}`", name.text()),
        severity: Severity::Error,
        code: DiagnosticCode::UnresolvedType,
        unused: false,
    });
}

fn inaccessible(range: TextRange, message: String, out: &mut Vec<Diagnostic>) {
    out.push(Diagnostic {
        range,
        message,
        severity: Severity::Error,
        code: DiagnosticCode::InaccessibleMember,
        unused: false,
    });
}

fn check_service_use(
    db: &dyn Db,
    file: SourceFile,
    graph: &ModuleGraph,
    access: Option<&ModuleAccess>,
    name: &ast::QualifiedName,
    out: &mut Vec<Diagnostic>,
) {
    let Some(class) = resolve_type(db, file, name) else {
        unresolved_type(name, out);
        return;
    };
    if let Some(access) = access {
        if let Some(message) = access.check_class(db, graph, class) {
            inaccessible(name.syntax().text_range(), message, out);
        }
    }
}

fn check_provides(
    db: &dyn Db,
    file: SourceFile,
    graph: &ModuleGraph,
    access: Option<&ModuleAccess>,
    provides: &ast::ProvidesDirective,
    out: &mut Vec<Diagnostic>,
) {
    let Some(service_name) = provides.name() else {
        return;
    };
    let Some(service) = resolve_type(db, file, &service_name) else {
        unresolved_type(&service_name, out);
        return;
    };
    if let Some(access) = access {
        if let Some(message) = access.check_class(db, graph, service) {
            inaccessible(service_name.syntax().text_range(), message, out);
            return;
        }
    }
    for provider_name in provides.targets() {
        let Some(provider) = resolve_type(db, file, &provider_name) else {
            unresolved_type(&provider_name, out);
            continue;
        };
        check_provider(db, service, provider, &provider_name, out);
    }
}

fn check_provider(
    db: &dyn Db,
    service: ClassId,
    provider: ClassId,
    name: &ast::QualifiedName,
    out: &mut Vec<Diagnostic>,
) {
    let Some(data) = hir::class_data(db, provider) else {
        return;
    };
    let range = name.syntax().text_range();
    let display = data.name.as_str();
    if data.flags.visibility() != hir::Visibility::Public {
        out.push(Diagnostic {
            range,
            message: base_db::tr!(
                "服务实现 `{display}` 不是 public",
                "The service implementation `{display}` is not public"
            ),
            severity: Severity::Error,
            code: DiagnosticCode::InvalidServiceProvider,
            unused: false,
        });
        return;
    }
    let provider_method = data.methods.iter().enumerate().find_map(|(idx, method)| {
        (!method.is_constructor
            && method.name == "provider"
            && method.params.is_empty()
            && method
                .flags
                .contains(hir::Modifiers::PUBLIC | hir::Modifiers::STATIC))
        .then_some(idx as u32)
    });
    if let Some(idx) = provider_method {
        let sig = hir::method_sig(
            db,
            hir::MethodId {
                class: provider,
                idx,
            },
        );
        if !hir::is_subtype(db, &sig.ret, &hir::Ty::class(service)) {
            out.push(Diagnostic {
                range,
                message: base_db::tr!(
                    "`provider()` 方法的返回类型必须是服务接口类型的子类型",
                    "The \"provider\" method return type must be a subtype of the service interface type"
                ),
                severity: Severity::Error,
                code: DiagnosticCode::InvalidServiceProvider,
                unused: false,
            });
        }
        return;
    }
    if !hir::is_subclass_of(db, provider, service) {
        out.push(Diagnostic {
            range,
            message: base_db::tr!(
                "服务实现类型必须是服务接口类型的子类型，或者有返回服务实现的 public static 无参 `provider()` 方法",
                "The service implementation type must be a subtype of the service interface type, or have a public static no-args method named \"provider\" returning the service implementation"
            ),
            severity: Severity::Error,
            code: DiagnosticCode::InvalidServiceProvider,
            unused: false,
        });
        return;
    }
    if data.is_interface() || data.flags.is_abstract() {
        out.push(Diagnostic {
            range,
            message: base_db::tr!(
                "服务实现 `{display}` 是抽象类",
                "The service implementation is an abstract class: `{display}`"
            ),
            severity: Severity::Error,
            code: DiagnosticCode::InvalidServiceProvider,
            unused: false,
        });
        return;
    }
    if data.outer.is_some() && !data.flags.is_static() {
        out.push(Diagnostic {
            range,
            message: base_db::tr!(
                "服务实现 `{display}` 是内部类",
                "The service implementation is an inner class: `{display}`"
            ),
            severity: Severity::Error,
            code: DiagnosticCode::InvalidServiceProvider,
            unused: false,
        });
        return;
    }
    match data.constructors().find(|(_, method)| method.params.is_empty()) {
        None => out.push(Diagnostic {
            range,
            message: base_db::tr!(
                "服务实现 `{display}` 没有默认构造器",
                "The service implementation does not have a default constructor: `{display}`"
            ),
            severity: Severity::Error,
            code: DiagnosticCode::InvalidServiceProvider,
            unused: false,
        }),
        Some((_, method)) if method.flags.visibility() != hir::Visibility::Public => {
            out.push(Diagnostic {
                range,
                message: base_db::tr!(
                    "服务实现的无参构造器不是 public：`{display}`",
                    "The no arguments constructor of the service implementation is not public: `{display}`"
                ),
                severity: Severity::Error,
                code: DiagnosticCode::InvalidServiceProvider,
                unused: false,
            })
        }
        Some(_) => {}
    };
}
