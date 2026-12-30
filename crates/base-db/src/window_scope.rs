//! 共享 daemon（`--shared`）里一个窗口看得到的范围。
//!
//! 几个窗口共用一个数据库，工作区的输入是它们的并集。按名字列出很多结果的查询要按范围筛，而且在
//! 截断之前：别的窗口的结果不能占掉名额。范围只用参数传给查询，不能从数据库上读"当前窗口"：
//! 缓存会把一个窗口的结果给另一个窗口。

use std::sync::Arc;

use rustc_hash::{FxHashMap, FxHashSet};
use smol_str::SmolStr;

use crate::{
    dir_is_within, file_entry, workspace, Db, FileId, FileKind, ModuleId, ResourceFile, SourceFile,
};

/// 窗口自己的工程。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowProject {
    pub modules: FxHashSet<ModuleId>,
    /// 单独打开时类路径上的库（[`crate::ClassPaths::library_of`] 的编号）
    pub libraries: FxHashSet<u32>,
    /// 和别的窗口的模块共用的源码目录：文件只记着其中一个模块
    pub shared_roots: FxHashSet<SmolStr>,
}

/// 不在 [`WindowProject::modules`] 里、但也属于这个窗口的文件。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowFiles {
    /// 打开的根（[`crate::file_dir`] 的形式）：下面不属于任何模块的文件都算
    pub roots: Vec<SmolStr>,
    /// 这个窗口开着的
    pub open: FxHashSet<FileId>,
}

/// 一个范围的内容。和 [`crate::Workspace`] 分开：名字解析、类型推断不读它，窗口加入、离开不会让
/// 它们失效。`files` 随着开关文件变，用低耐久度。
#[salsa::input(debug)]
pub struct ScopeContents {
    #[returns(ref)]
    pub project: Arc<WindowProject>,
    #[returns(ref)]
    pub files: Arc<WindowFiles>,
}

/// 一次请求看得到的范围。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowScope {
    /// 整个数据库：不加 `--shared` 的进程，和 daemon 里整个进程只做一份的预热
    All,
    Window(ScopeContents),
    /// daemon 里没有声明过根的连接
    Nothing,
}

impl WindowScope {
    /// 工作区源码文件 `file_id` 是否在范围里。
    pub fn has_file(self, db: &dyn Db, file_id: FileId) -> bool {
        let contents = match self {
            WindowScope::All => return true,
            WindowScope::Window(contents) => contents,
            WindowScope::Nothing => return false,
        };
        let Some(entry) = file_entry(db, file_id) else {
            return false;
        };
        let FileKind::Workspace { module, .. } = entry.kind else {
            return false;
        };
        // 自己的模块的文件不必读 `files`：它随着开关文件变
        let project = contents.project(db);
        if module.is_some_and(|module| project.modules.contains(&module)) {
            return true;
        }
        let within = |root: &SmolStr| dir_is_within(entry.source.dir(db), root);
        if project.shared_roots.iter().any(within) {
            return true;
        }
        let files = contents.files(db);
        files.open.contains(&file_id) || (module.is_none() && files.roots.iter().any(within))
    }

    /// 文件 `file_id` 里的用法要不要列出：范围里的源码，和类路径上的库打开着的源码。
    /// 认不出来自哪个库的库源码也列出。
    pub fn has_usages_in(self, db: &dyn Db, file_id: FileId) -> bool {
        if self == WindowScope::All {
            return true;
        }
        match file_entry(db, file_id).map(|entry| entry.kind) {
            Some(FileKind::Library { container }) => match container {
                Some(container) => self.has_container(db, container),
                None => self != WindowScope::Nothing,
            },
            _ => self.has_file(db, file_id),
        }
    }

    /// 平台 `platform` 是不是范围里的模块用的：别的窗口的 JDK 可以是另一个版本。没有模块时用工作区的。
    pub fn has_platform(self, db: &dyn Db, platform: u32) -> bool {
        match self {
            WindowScope::All => true,
            WindowScope::Window(contents) => {
                let modules = &contents.project(db).modules;
                let plan = workspace(db).platforms(db);
                (modules.is_empty() && platform == 0)
                    || modules
                        .iter()
                        .any(|module| plan.platform(*module) == platform)
            }
            WindowScope::Nothing => false,
        }
    }

    /// 类路径容器 `container`（全局编号）里的类是否在范围里。JDK 的都在：按名字列类时
    /// 只看 [`Self::has_platform`] 的平台。
    pub fn has_container(self, db: &dyn Db, container: u32) -> bool {
        match self {
            WindowScope::All => true,
            WindowScope::Window(contents) => workspace(db)
                .class_paths(db)
                .library_of(container)
                .is_none_or(|library| contents.project(db).libraries.contains(&library)),
            WindowScope::Nothing => false,
        }
    }
}

/// 按打开它们的窗口给模块和目录分组：同一组的内容由同样的几个窗口打开。
///
/// [`WindowScope`] 跟着请求走；诊断、类型推断这些按文件缓存、各窗口共用的结果没有请求可问，
/// 只能看文件自己属于哪些窗口。一个模块由几个窗口打开时，看得到这些窗口的全部内容。
/// 只有一个窗口，或者各窗口打开的一样时是空的，什么也不筛。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowGroups {
    groups: Vec<GroupContents>,
    modules: FxHashMap<ModuleId, u32>,
    /// 打开的根（[`crate::file_dir`] 的形式），深的在前
    roots: Vec<(SmolStr, u32)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct GroupContents {
    /// 打开这一组的窗口（下标，从小到大）
    windows: Vec<usize>,
    modules: FxHashSet<ModuleId>,
    libraries: FxHashSet<u32>,
}

impl WindowGroups {
    /// `windows` 是各个窗口的工程和打开的根。
    pub fn new(windows: &[(&WindowProject, &[SmolStr])]) -> WindowGroups {
        let same = |window: &(&WindowProject, &[SmolStr])| *window == windows[0];
        if windows.iter().all(same) {
            return WindowGroups::default();
        }
        let mut owners: FxHashMap<ModuleId, Vec<usize>> = FxHashMap::default();
        let mut root_owners: FxHashMap<&SmolStr, Vec<usize>> = FxHashMap::default();
        for (window, (project, roots)) in windows.iter().enumerate() {
            for module in &project.modules {
                owners.entry(*module).or_default().push(window);
            }
            for root in *roots {
                let owners = root_owners.entry(root).or_default();
                if owners.last() != Some(&window) {
                    owners.push(window);
                }
            }
        }
        let mut res = WindowGroups::default();
        let mut group_of = |owners: Vec<usize>| {
            let known = res.groups.iter().position(|group| group.windows == owners);
            known.unwrap_or_else(|| {
                let mut group = GroupContents::default();
                for window in &owners {
                    let project = windows[*window].0;
                    group.modules.extend(&project.modules);
                    group.libraries.extend(&project.libraries);
                }
                group.windows = owners;
                res.groups.push(group);
                res.groups.len() - 1
            }) as u32
        };
        // 编号和哈希表的顺序无关：同样的窗口得到同样的结果
        let mut owners: Vec<_> = owners.into_iter().collect();
        owners.sort_unstable();
        for (module, owners) in owners {
            res.modules.insert(module, group_of(owners));
        }
        let mut root_owners: Vec<_> = root_owners.into_iter().collect();
        root_owners.sort_unstable_by_key(|(root, _)| (std::cmp::Reverse(root.len()), *root));
        for (root, owners) in root_owners {
            res.roots.push((root.clone(), group_of(owners)));
        }
        res
    }

    fn of(&self, module: Option<ModuleId>, dir: &str) -> WindowGroup {
        WindowGroup(match module {
            Some(module) => self.modules.get(&module).copied(),
            None => {
                let mut roots = self.roots.iter();
                roots
                    .find(|(root, _)| dir_is_within(dir, root))
                    .map(|(_, group)| *group)
            }
        })
    }
}

/// 决定一个文件属于哪一组的位置。按文件缓存的结果依赖它，不直接依赖 [`WindowGroup`]：窗口加入、离开时
/// 编号会变，看得到的内容多半没变。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Place {
    Module(ModuleId),
    /// 不属于任何模块的文件所在的目录（[`crate::file_dir`] 的形式）
    Loose(SmolStr),
    Library,
}

impl Place {
    pub fn new(db: &dyn Db, file: SourceFile, kind: FileKind) -> Place {
        match kind {
            FileKind::Workspace {
                module: Some(module),
                ..
            } => Place::Module(module),
            FileKind::Workspace { module: None, .. } => Place::Loose(file.dir(db).clone()),
            FileKind::Library { .. } => Place::Library,
        }
    }
}

/// [`WindowGroups`] 里的一组；`None` 是全部内容。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct WindowGroup(Option<u32>);

impl WindowGroup {
    pub const ALL: WindowGroup = WindowGroup(None);

    /// 全部的组，用来预热；不分组时只有 [`Self::ALL`]。
    pub fn every(db: &dyn Db) -> Vec<WindowGroup> {
        match workspace(db).window_groups(db).groups.len() as u32 {
            0 => vec![WindowGroup::ALL],
            count => (0..count).map(|group| WindowGroup(Some(group))).collect(),
        }
    }

    pub fn of(db: &dyn Db, place: &Place) -> WindowGroup {
        match place {
            Place::Module(module) => workspace(db).window_groups(db).of(Some(*module), ""),
            Place::Loose(dir) => workspace(db).window_groups(db).of(None, dir),
            Place::Library => WindowGroup::ALL,
        }
    }

    pub fn of_resource(db: &dyn Db, resource: &ResourceFile) -> WindowGroup {
        workspace(db)
            .window_groups(db)
            .of(resource.module, &resource.dir)
    }

    fn contents(self, db: &dyn Db) -> Option<&GroupContents> {
        workspace(db).window_groups(db).groups.get(self.0? as usize)
    }

    /// 什么也不筛。
    pub fn is_all(self, db: &dyn Db) -> bool {
        self.contents(db).is_none()
    }

    pub fn has_module(self, db: &dyn Db, module: ModuleId) -> bool {
        self.contents(db)
            .is_none_or(|group| group.modules.contains(&module))
    }

    /// 模块 `module`（没有模块时是目录 `dir`）里的内容看不看得到。不在任何打开的根下的谁都看得到。
    pub fn has_place(self, db: &dyn Db, module: Option<ModuleId>, dir: &str) -> bool {
        let Some(own) = self.contents(db) else {
            return true;
        };
        match module {
            Some(module) => own.modules.contains(&module),
            None => workspace(db)
                .window_groups(db)
                .of(None, dir)
                .contents(db)
                .is_none_or(|other| {
                    let mut windows = other.windows.iter();
                    windows.any(|window| own.windows.contains(window))
                }),
        }
    }

    pub fn has_kind(self, db: &dyn Db, file: SourceFile, kind: FileKind) -> bool {
        match kind {
            FileKind::Workspace { module, .. } => self.has_place(db, module, file.dir(db)),
            FileKind::Library { .. } => true,
        }
    }

    pub fn has_file(self, db: &dyn Db, file: SourceFile) -> bool {
        self.is_all(db)
            || file_entry(db, file.file_id(db))
                .is_some_and(|entry| self.has_kind(db, file, entry.kind))
    }

    pub fn has_resource(self, db: &dyn Db, resource: &ResourceFile) -> bool {
        self.has_place(db, resource.module, &resource.dir)
    }

    /// 类路径容器 `container`（全局编号）看不看得到。JDK 的都看得到。
    pub fn has_container(self, db: &dyn Db, container: u32) -> bool {
        self.contents(db).is_none_or(|group| {
            let library = workspace(db).class_paths(db).library_of(container);
            library.is_none_or(|library| group.libraries.contains(&library))
        })
    }
}
