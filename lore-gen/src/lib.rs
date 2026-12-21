//! Lore generation pipeline: intake, local-first sources, skill graph,
//! authoring, sceptical fact-checking, pedagogy lint, and quarantine
//! (LORE-BUILD.md §9).

pub mod graph;
pub mod pipeline;
pub mod sources;

pub use graph::{BLOOM_VERBS, GraphError, SkillGraph, SkillNode, validate_skill_graph};
pub use pipeline::{
    AuthoredItem, Claim, FactChecker, FactVerdict, GateOutcome, LlamaServerConfig, PedagogyError,
    ProofBadge, QuarantineEntry, StrictLexicalFactChecker, build_author_system_prompt, exercise_id,
    lint_pedagogy, run_accuracy_gate,
};
pub use sources::{DomainAllowlist, SourceChunk, SourceMeta, chunk_document, compute_content_hash};
