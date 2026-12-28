//! Local hard-range mediation works on distinct dependency occurrences.
//!
//! The ordinary Maven importer can expand a nearest version immediately for
//! soft versions. Hard constraints require choosing a live occurrence before
//! expanding its *selected* classpath: both the version and its path matter.
//! This module deliberately keeps graph selection independent of filesystem
//! resolution and of the importer's missing-artifact accounting.

use std::{cmp::Ordering, collections::VecDeque, sync::Arc};

use base_db::Scope;
use rustc_hash::{FxHashMap, FxHashSet};

use super::{
    artifact_extension, combine_scope, compare_versions, in_range, maven_scope_rank, parse_range,
    Coord, RangeBound, RawDep,
};

const MAX_OCCURRENCES: usize = 16_384;
const MAX_DEPTH: usize = 128;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct ConflictKey {
    pub(super) coord: Coord,
    extension: &'static str,
    classifier: Option<String>,
}

impl ConflictKey {
    pub(super) fn new(dep: &RawDep, coord: Coord) -> Self {
        let kind = dep.kind.as_deref().unwrap_or("jar");
        Self {
            coord,
            extension: artifact_extension(kind),
            classifier: dep
                .classifier
                .clone()
                .or_else(|| (kind == "test-jar").then(|| "tests".to_owned())),
        }
    }
}

/// Not every version is a hard constraint. The concrete artifact version of a
/// soft request may lose to another candidate; `[1.0]` is an exact hard range.
#[derive(Clone, Debug)]
pub(super) enum Requirement {
    Soft,
    Hard {
        spec: Arc<str>,
        bounds: Arc<[(RangeBound, RangeBound)]>,
    },
}

impl Requirement {
    pub(super) fn of(spec: &str) -> Self {
        parse_range(spec).map_or(Self::Soft, |bounds| Self::Hard {
            spec: Arc::from(spec),
            bounds: Arc::from(bounds),
        })
    }

    fn accepts(&self, version: &str) -> bool {
        match self {
            Self::Soft => true,
            Self::Hard { bounds, .. } => bounds.iter().any(|range| in_range(version, range)),
        }
    }

    fn spec(&self) -> Option<&str> {
        match self {
            Self::Soft => None,
            Self::Hard { spec, .. } => Some(spec),
        }
    }
}

/// Scope is not an intrinsic property of the selected version. The direct
/// request can determine the final scope even when a transitive occurrence wins.
/// Keep declared/managed scope until the parent itself has been mediated.
#[derive(Clone, Copy, Debug)]
pub(super) enum EdgeScope {
    Direct(Scope),
    Transitive {
        declared: Scope,
        managed: Option<Scope>,
    },
}

impl EdgeScope {
    fn effective(self, parent: Option<Scope>) -> Option<Scope> {
        match self {
            Self::Direct(scope) => Some(scope),
            Self::Transitive { declared, managed } => {
                combine_scope(parent?, declared).map(|derived| managed.unwrap_or(derived))
            }
        }
    }
}

pub(super) type NodeId = usize;

pub(super) struct Occurrence<T> {
    pub(super) key: ConflictKey,
    pub(super) version: String,
    requirement: Requirement,
    parent: Option<NodeId>,
    // Original tree positions. Candidate versions of one dependency have the
    // same path, but remain distinct arena nodes until conflict selection.
    path: Vec<usize>,
    scope: EdgeScope,
    pub(super) payload: T,
}

pub(super) struct Candidate<T> {
    pub(super) key: ConflictKey,
    pub(super) version: String,
    pub(super) requirement: Requirement,
    pub(super) scope: EdgeScope,
    pub(super) payload: T,
}

pub(super) struct Graph<T> {
    pub(super) nodes: Vec<Occurrence<T>>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum SelectError {
    Limit,
    Cycle,
    Conflict {
        key: ConflictKey,
        requirements: Vec<String>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Selected {
    pub(super) node: NodeId,
    pub(super) scope: Scope,
}

impl<T> Graph<T> {
    pub(super) fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    pub(super) fn push(
        &mut self,
        parent: Option<NodeId>,
        position: usize,
        candidate: Candidate<T>,
    ) -> Result<NodeId, SelectError> {
        if self.nodes.len() >= MAX_OCCURRENCES {
            return Err(SelectError::Limit);
        }
        let mut path = parent.map_or_else(Vec::new, |id| self.nodes[id].path.clone());
        if path.len() >= MAX_DEPTH {
            return Err(SelectError::Limit);
        }
        path.push(position);
        let id = self.nodes.len();
        self.nodes.push(Occurrence {
            key: candidate.key,
            version: candidate.version,
            requirement: candidate.requirement,
            parent,
            path,
            scope: candidate.scope,
            payload: candidate.payload,
        });
        Ok(id)
    }

    /// Resolve parent conflict groups before their descendants. A losing
    /// occurrence's children are never active, so their requirements cannot
    /// constrain later groups. Reject conflict cycles here rather than guess
    /// an order; supporting resolver SCCs requires an explicit later phase.
    pub(super) fn select(&self) -> Result<Vec<Selected>, SelectError> {
        let mut ids: FxHashMap<&ConflictKey, usize> = FxHashMap::default();
        let mut groups: Vec<Vec<NodeId>> = Vec::new();
        let mut node_groups = Vec::with_capacity(self.nodes.len());
        for (id, node) in self.nodes.iter().enumerate() {
            let group = *ids.entry(&node.key).or_insert_with(|| {
                let index = groups.len();
                groups.push(Vec::new());
                index
            });
            groups[group].push(id);
            node_groups.push(group);
        }
        let mut children = vec![Vec::new(); groups.len()];
        let mut indegree = vec![0usize; groups.len()];
        let mut edges = FxHashSet::default();
        for (id, node) in self.nodes.iter().enumerate() {
            let Some(parent) = node.parent else { continue };
            let (from, to) = (node_groups[parent], node_groups[id]);
            if from == to {
                return Err(SelectError::Cycle);
            }
            if edges.insert((from, to)) {
                children[from].push(to);
                indegree[to] += 1;
            }
        }
        let mut queue: VecDeque<_> = indegree
            .iter()
            .enumerate()
            .filter_map(|(id, &n)| (n == 0).then_some(id))
            .collect();
        let mut selected = vec![None; self.nodes.len()];
        let mut visited = 0;
        while let Some(group) = queue.pop_front() {
            visited += 1;
            let active: Vec<_> = groups[group]
                .iter()
                .filter_map(|&id| {
                    let node = &self.nodes[id];
                    let parent_scope = match node.parent {
                        Some(parent) => Some(selected[parent]?),
                        None => None,
                    };
                    node.scope.effective(parent_scope).map(|scope| (id, scope))
                })
                .collect();
            if !active.is_empty() {
                let scope = active
                    .iter()
                    .find_map(|&(id, scope)| self.nodes[id].parent.is_none().then_some(scope))
                    .or_else(|| {
                        active
                            .iter()
                            .map(|&(_, scope)| scope)
                            .max_by_key(|scope| maven_scope_rank(*scope))
                    })
                    .expect("nonempty conflict group");
                let accepts = |candidate: NodeId| {
                    active.iter().all(|&(id, _)| {
                        self.nodes[id]
                            .requirement
                            .accepts(&self.nodes[candidate].version)
                    })
                };
                let winner = active
                    .iter()
                    .map(|&(id, _)| id)
                    .filter(|&id| accepts(id))
                    .reduce(|winner, candidate| {
                        if self.nearer(candidate, winner) {
                            candidate
                        } else {
                            winner
                        }
                    });
                let Some(winner) = winner else {
                    let mut requirements: Vec<_> = active
                        .iter()
                        .filter_map(|&(id, _)| self.nodes[id].requirement.spec().map(str::to_owned))
                        .collect();
                    requirements.sort();
                    requirements.dedup();
                    return Err(SelectError::Conflict {
                        key: self.nodes[active[0].0].key.clone(),
                        requirements,
                    });
                };
                selected[winner] = Some(scope);
            }
            for &child in &children[group] {
                indegree[child] -= 1;
                if indegree[child] == 0 {
                    queue.push_back(child);
                }
            }
        }
        if visited != groups.len() {
            return Err(SelectError::Cycle);
        }
        let mut result: Vec<_> = selected
            .into_iter()
            .enumerate()
            .filter_map(|(node, scope)| scope.map(|scope| Selected { node, scope }))
            .collect();
        result.sort_by(|a, b| self.nodes[a.node].path.cmp(&self.nodes[b.node].path));
        Ok(result)
    }

    fn nearer(&self, candidate: NodeId, winner: NodeId) -> bool {
        let candidate = &self.nodes[candidate];
        let winner = &self.nodes[winner];
        if candidate.parent == winner.parent {
            // Sibling candidates of a range: prefer the higher feasible version.
            compare_versions(&candidate.version, &winner.version) == Ordering::Greater
        } else {
            // Different dependency paths: nearest first, then the first declaration.
            (candidate.path.len(), &candidate.path) < (winner.path.len(), &winner.path)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(
        graph: &mut Graph<&'static str>,
        parent: Option<NodeId>,
        position: usize,
        artifact: &str,
        version: &str,
        spec: &str,
        scope: Scope,
        label: &'static str,
    ) -> NodeId {
        let dep = RawDep {
            group: "g".into(),
            artifact: artifact.into(),
            ..RawDep::default()
        };
        graph
            .push(
                parent,
                position,
                Candidate {
                    key: ConflictKey::new(&dep, dep.coord()),
                    version: version.into(),
                    requirement: Requirement::of(spec),
                    scope: if parent.is_none() {
                        EdgeScope::Direct(scope)
                    } else {
                        EdgeScope::Transitive {
                            declared: scope,
                            managed: None,
                        }
                    },
                    payload: label,
                },
            )
            .unwrap()
    }

    fn selected(graph: &Graph<&'static str>) -> Vec<(&'static str, Scope)> {
        graph
            .select()
            .unwrap()
            .into_iter()
            .map(|node| (graph.nodes[node.node].payload, node.scope))
            .collect()
    }

    #[test]
    fn range_winner_moves_path_and_replaces_descendants_but_keeps_direct_scope() {
        let mut g = Graph::new();
        let old = add(
            &mut g,
            None,
            0,
            "lib",
            "1.0",
            "1.0",
            Scope::Runtime,
            "old-lib",
        );
        add(
            &mut g,
            Some(old),
            0,
            "leaf",
            "1.0",
            "1.0",
            Scope::Compile,
            "old-leaf",
        );
        add(
            &mut g,
            None,
            1,
            "marker",
            "1",
            "1",
            Scope::Compile,
            "marker",
        );
        let parent = add(
            &mut g,
            None,
            2,
            "parent",
            "1",
            "1",
            Scope::Compile,
            "parent",
        );
        let low = add(
            &mut g,
            Some(parent),
            0,
            "lib",
            "1.1",
            "[1.1,2)",
            Scope::Compile,
            "low-lib",
        );
        add(
            &mut g,
            Some(low),
            0,
            "leaf",
            "1.1",
            "1.1",
            Scope::Compile,
            "low-leaf",
        );
        let high = add(
            &mut g,
            Some(parent),
            0,
            "lib",
            "1.3",
            "[1.1,2)",
            Scope::Compile,
            "high-lib",
        );
        add(
            &mut g,
            Some(high),
            0,
            "leaf",
            "1.3",
            "1.3",
            Scope::Compile,
            "high-leaf",
        );
        assert_eq!(
            selected(&g),
            [
                ("marker", Scope::Compile),
                ("parent", Scope::Compile),
                ("high-lib", Scope::Runtime),
                ("high-leaf", Scope::Runtime)
            ]
        );
    }

    #[test]
    fn range_intersection_can_select_nonmax_candidate_from_earlier_parent() {
        let mut g = Graph::new();
        let left = add(&mut g, None, 0, "left", "1", "1", Scope::Compile, "left");
        let right = add(&mut g, None, 1, "right", "1", "1", Scope::Compile, "right");
        add(
            &mut g,
            Some(left),
            0,
            "lib",
            "1.1",
            "[1.0,1.2],[2.0]",
            Scope::Compile,
            "left-low",
        );
        add(
            &mut g,
            Some(left),
            0,
            "lib",
            "1.2",
            "[1.0,1.2],[2.0]",
            Scope::Compile,
            "left-common",
        );
        add(
            &mut g,
            Some(left),
            0,
            "lib",
            "2.0",
            "[1.0,1.2],[2.0]",
            Scope::Compile,
            "left-max",
        );
        add(
            &mut g,
            Some(right),
            0,
            "lib",
            "1.2",
            "[1.1,1.3]",
            Scope::Compile,
            "right-common",
        );
        add(
            &mut g,
            Some(right),
            0,
            "lib",
            "1.3",
            "[1.1,1.3]",
            Scope::Compile,
            "right-max",
        );
        assert_eq!(
            selected(&g),
            [
                ("left", Scope::Compile),
                ("left-common", Scope::Compile),
                ("right", Scope::Compile)
            ]
        );
    }

    #[test]
    fn loser_parent_cannot_contribute_a_hard_constraint() {
        let mut g = Graph::new();
        let first = add(
            &mut g,
            None,
            0,
            "parent",
            "1",
            "1",
            Scope::Compile,
            "first-parent",
        );
        add(
            &mut g,
            Some(first),
            0,
            "lib",
            "1.0",
            "1.0",
            Scope::Compile,
            "first-lib",
        );
        let wrapper = add(
            &mut g,
            None,
            1,
            "wrapper",
            "1",
            "1",
            Scope::Compile,
            "wrapper",
        );
        let loser = add(
            &mut g,
            Some(wrapper),
            0,
            "parent",
            "2",
            "2",
            Scope::Compile,
            "loser-parent",
        );
        add(
            &mut g,
            Some(loser),
            0,
            "lib",
            "1.3",
            "[1.1,2)",
            Scope::Compile,
            "loser-lib",
        );
        assert_eq!(
            selected(&g),
            [
                ("first-parent", Scope::Compile),
                ("first-lib", Scope::Compile),
                ("wrapper", Scope::Compile)
            ]
        );
    }

    #[test]
    fn hard_singleton_conflict_and_conflict_cycles_are_explicit() {
        let mut g = Graph::new();
        add(
            &mut g,
            None,
            0,
            "lib",
            "1.0",
            "[1.0]",
            Scope::Compile,
            "hard-lib",
        );
        let parent = add(
            &mut g,
            None,
            1,
            "parent",
            "1",
            "1",
            Scope::Compile,
            "parent",
        );
        add(
            &mut g,
            Some(parent),
            0,
            "lib",
            "1.3",
            "[1.1,2)",
            Scope::Compile,
            "other-lib",
        );
        assert!(matches!(g.select(), Err(SelectError::Conflict { .. })));
        let mut g = Graph::new();
        let a = add(&mut g, None, 0, "a", "1", "1", Scope::Compile, "a");
        let b = add(&mut g, Some(a), 0, "b", "1", "1", Scope::Compile, "b");
        add(&mut g, Some(b), 0, "a", "2", "2", Scope::Compile, "a-cycle");
        assert_eq!(g.select(), Err(SelectError::Cycle));
    }
}
