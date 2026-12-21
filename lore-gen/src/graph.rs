//! Skill graph validation (LORE-BUILD.md §9.3).
//!
//! Enforces three hard invariants before authoring runs:
//! 1. Acyclic prerequisite edges (verified via Kahn's topological sort).
//! 2. Every skill objective starts with an approved Bloom verb.
//! 3. Every skill maps to at least one retrieved source chunk id.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

/// Approved Bloom verbs for node objectives (LORE-BUILD.md §7).
pub const BLOOM_VERBS: &[&str] = &[
    "recall", "identify", "explain", "describe", "apply", "use", "analyse", "analyze", "compare",
    "build", "produce", "write", "create",
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SkillNode {
    pub id: String,
    pub unit_id: String,
    pub title: String,
    pub objective: String,
    pub prerequisites: Vec<String>,
    pub chunk_ids: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SkillGraph {
    pub course_id: String,
    pub nodes: Vec<SkillNode>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphError {
    DuplicateNodeId(String),
    UnknownPrerequisite { node_id: String, prereq_id: String },
    CycleDetected(Vec<String>),
    MissingBloomVerb { node_id: String, objective: String },
    MissingSourceChunks { node_id: String },
    UnknownChunkId { node_id: String, chunk_id: String },
}

/// Validate a skill graph and return a valid topological learning order.
pub fn validate_skill_graph(
    graph: &SkillGraph,
    known_chunks: &BTreeSet<String>,
) -> Result<Vec<String>, Vec<GraphError>> {
    let mut errors = Vec::new();
    let mut node_ids = BTreeSet::new();
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for node in &graph.nodes {
        if !node_ids.insert(node.id.clone()) {
            errors.push(GraphError::DuplicateNodeId(node.id.clone()));
            continue;
        }
        in_degree.entry(node.id.clone()).or_insert(0);

        let first_word = node
            .objective
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_matches(|c: char| !c.is_alphabetic())
            .to_lowercase();
        if !BLOOM_VERBS.contains(&first_word.as_str()) {
            errors.push(GraphError::MissingBloomVerb {
                node_id: node.id.clone(),
                objective: node.objective.clone(),
            });
        }

        if node.chunk_ids.is_empty() {
            errors.push(GraphError::MissingSourceChunks {
                node_id: node.id.clone(),
            });
        } else {
            for cid in &node.chunk_ids {
                if !known_chunks.contains(cid) {
                    errors.push(GraphError::UnknownChunkId {
                        node_id: node.id.clone(),
                        chunk_id: cid.clone(),
                    });
                }
            }
        }
    }

    for node in &graph.nodes {
        for prereq in &node.prerequisites {
            if !node_ids.contains(prereq) {
                errors.push(GraphError::UnknownPrerequisite {
                    node_id: node.id.clone(),
                    prereq_id: prereq.clone(),
                });
            } else {
                *in_degree.entry(node.id.clone()).or_insert(0) += 1;
                dependents
                    .entry(prereq.clone())
                    .or_default()
                    .push(node.id.clone());
            }
        }
    }

    // Kahn's algorithm for deterministic topological ordering & cycle detection.
    let mut queue: VecDeque<String> = in_degree
        .iter()
        .filter(|&(_, deg)| *deg == 0)
        .map(|(id, _)| id.clone())
        .collect();
    let mut order = Vec::with_capacity(node_ids.len());

    while let Some(curr) = queue.pop_front() {
        order.push(curr.clone());
        if let Some(deps) = dependents.get(&curr) {
            for dep in deps {
                if let Some(deg) = in_degree.get_mut(dep) {
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(dep.clone());
                    }
                }
            }
        }
    }

    if order.len() < node_ids.len() {
        let cyclic: Vec<String> = in_degree
            .into_iter()
            .filter(|(_, deg)| *deg > 0)
            .map(|(id, _)| id)
            .collect();
        errors.push(GraphError::CycleDetected(cyclic));
    }

    if errors.is_empty() {
        Ok(order)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunks(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn valid_dag_produces_topological_order() {
        let g = SkillGraph {
            course_id: "rust-ownership".into(),
            nodes: vec![
                SkillNode {
                    id: "own-1".into(),
                    unit_id: "1".into(),
                    title: "Ownership rules".into(),
                    objective: "Recall the three ownership rules".into(),
                    prerequisites: vec![],
                    chunk_ids: vec!["rust-1".into()],
                },
                SkillNode {
                    id: "own-2".into(),
                    unit_id: "1".into(),
                    title: "Move semantics".into(),
                    objective: "Explain why assigning a String moves it".into(),
                    prerequisites: vec!["own-1".into()],
                    chunk_ids: vec!["rust-1".into()],
                },
            ],
        };
        let order = validate_skill_graph(&g, &chunks(&["rust-1"])).expect("valid DAG");
        assert_eq!(order, vec!["own-1", "own-2"]);
    }

    #[test]
    fn rejects_cycle_bad_bloom_and_missing_chunk() {
        let g = SkillGraph {
            course_id: "bad".into(),
            nodes: vec![
                SkillNode {
                    id: "a".into(),
                    unit_id: "1".into(),
                    title: "A".into(),
                    objective: "Learn something vague".into(),
                    prerequisites: vec!["b".into()],
                    chunk_ids: vec![],
                },
                SkillNode {
                    id: "b".into(),
                    unit_id: "1".into(),
                    title: "B".into(),
                    objective: "Apply A".into(),
                    prerequisites: vec!["a".into()],
                    chunk_ids: vec!["missing".into()],
                },
            ],
        };
        let errs = validate_skill_graph(&g, &chunks(&["rust-1"])).expect_err("must reject");
        assert!(
            errs.iter()
                .any(|e| matches!(e, GraphError::CycleDetected(_)))
        );
        assert!(
            errs.iter()
                .any(|e| matches!(e, GraphError::MissingBloomVerb { .. }))
        );
        assert!(
            errs.iter()
                .any(|e| matches!(e, GraphError::MissingSourceChunks { .. }))
        );
        assert!(
            errs.iter()
                .any(|e| matches!(e, GraphError::UnknownChunkId { .. }))
        );
    }
}
