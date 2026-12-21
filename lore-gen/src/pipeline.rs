//! Authoring → Double-key check → Sceptical fact-check → Pedagogy lint →
//! Quarantine accuracy pipeline (LORE-BUILD.md §9.4–§9.11).

use std::collections::{BTreeMap, BTreeSet};

use lore_core::{Answer, Exercise, combined_ai_system_rules};

/// Build the shared system instruction for any authoring LLM (local or cloud),
/// embedding Lore's universal pronunciation, practical lab/file-format, video
/// snippet, and §9 grounding/pedagogy rules.
pub fn build_author_system_prompt(course_topic: &str, learner_native_language: &str) -> String {
    let shared_rules = combined_ai_system_rules();
    format!(
        "You are authoring grounded, retrieval-first micro-lessons for Lore.\n\
         Course topic: {course_topic}\n\
         Learner native language: {learner_native_language}\n\
         Rules:\n\
         1. Only state facts supported by the provided source chunks; cite chunk IDs.\n\
         2. Keep explanation cards under 40 words and always follow with a question.\n\
         3. Exactly one correct answer per exercise, plausible distractors, no answer leaks.\n\
         4. {shared_rules}"
    )
}
use serde::{Deserialize, Serialize};

use crate::sources::SourceChunk;

/// Proof badge carried by every published exercise (LORE-BUILD.md §9.9).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProofBadge {
    Executed,
    Sourced,
    Community,
}

/// Factual claim paired with the chunk ids that must support it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub text: String,
    pub chunk_ids: Vec<String>,
}

/// Candidate item produced by the author stage before verification.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AuthoredItem {
    pub exercise: Exercise,
    pub claims: Vec<Claim>,
    pub primary_answer: Answer,
    pub secondary_answer: Answer,
    pub explanation_card: Option<String>,
}

/// Sceptical reviewer verdict (LORE-BUILD.md §9.5).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FactVerdict {
    Supported,
    Unsupported,
    Contradicted,
}

/// Interface for sceptical claim verification (implemented deterministically for
/// tests/offline checks and pluggable with local `llama-server`).
pub trait FactChecker {
    fn verify(&self, claim: &Claim, cited_chunks: &[&SourceChunk]) -> FactVerdict;
}

/// Configuration contract for the local `llama-server` OpenAI-compatible LLM
/// (Qwen 4 35B-A3B, JSON-schema constrained output; LORE-BUILD.md §5 & §6).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct LlamaServerConfig {
    pub endpoint: String,
    pub model: String,
    pub timeout_secs: u64,
    pub gpu_only: bool,
}

impl Default for LlamaServerConfig {
    fn default() -> Self {
        Self {
            endpoint: "http://127.0.0.1:8080/v1/chat/completions".into(),
            model: "qwen4-35b-a3b".into(),
            timeout_secs: 60,
            // LORE-BUILD.md §6: never fall back to CPU inference silently.
            gpu_only: true,
        }
    }
}

/// Deterministic offline sceptical reviewer: rejects empty citations, explicit
/// contradictions (e.g. `"never"` vs `"always"` / negation mismatch), and any
/// claim whose key content terms are missing from its cited chunks.
pub struct StrictLexicalFactChecker;

impl StrictLexicalFactChecker {
    fn keywords(text: &str) -> BTreeSet<String> {
        const STOP: &[&str] = &[
            "the", "and", "for", "with", "that", "this", "from", "are", "was", "were", "has",
            "have", "can", "only", "when", "into", "each", "one", "its", "not", "yes", "means",
        ];
        text.to_lowercase()
            .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '.' && c != '-')
            .filter(|w| w.chars().count() >= 3 && !STOP.contains(w))
            .map(String::from)
            .collect()
    }

    fn has_negation(text: &str) -> bool {
        let lower = text.to_lowercase();
        [
            "never",
            "cannot",
            "can't",
            "does not",
            "doesn't",
            "no longer",
            "false",
            "illegal",
        ]
        .iter()
        .any(|tok| lower.contains(tok))
    }
}

impl FactChecker for StrictLexicalFactChecker {
    fn verify(&self, claim: &Claim, cited_chunks: &[&SourceChunk]) -> FactVerdict {
        if claim.chunk_ids.is_empty() || cited_chunks.is_empty() {
            return FactVerdict::Unsupported;
        }
        let corpus = cited_chunks
            .iter()
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");

        // Detect obvious polarity flips against the source chunk.
        if Self::has_negation(&claim.text) != Self::has_negation(&corpus) {
            return FactVerdict::Contradicted;
        }

        let claim_words = Self::keywords(&claim.text);
        if claim_words.is_empty() {
            return FactVerdict::Unsupported;
        }
        let corpus_words = Self::keywords(&corpus);
        let supported_hits = claim_words.intersection(&corpus_words).count();
        let coverage = (supported_hits as f64) / (claim_words.len() as f64);

        if coverage >= 0.7 {
            FactVerdict::Supported
        } else {
            FactVerdict::Unsupported
        }
    }
}

/// Errors produced by the pedagogy linter (LORE-BUILD.md §7 & §9.7).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum PedagogyError {
    DoubleKeyMismatch,
    MissingCitations,
    ExplanationTooLong { words: usize },
    InvalidCorrectIndex,
    DuplicateOption(String),
    AnswerLeakedInPrompt(String),
}

/// Extract exercise id for logging and quarantine.
pub fn exercise_id(ex: &Exercise) -> &str {
    match ex {
        Exercise::MultipleChoice { id, .. }
        | Exercise::TapToBuild { id, .. }
        | Exercise::MatchPairs { id, .. }
        | Exercise::FillBlank { id, .. }
        | Exercise::TypeAnswer { id, .. }
        | Exercise::ReorderLines { id, .. } => id.as_str(),
    }
}

/// Run deterministic pedagogy rules against an authored item.
pub fn lint_pedagogy(item: &AuthoredItem) -> Result<(), Vec<PedagogyError>> {
    let mut errors = Vec::new();

    if item.primary_answer != item.secondary_answer {
        errors.push(PedagogyError::DoubleKeyMismatch);
    }

    if item.claims.is_empty() || item.claims.iter().any(|c| c.chunk_ids.is_empty()) {
        errors.push(PedagogyError::MissingCitations);
    }

    if let Some(card) = &item.explanation_card {
        let words = card.split_whitespace().count();
        if words >= 40 {
            errors.push(PedagogyError::ExplanationTooLong { words });
        }
    }

    if let Exercise::MultipleChoice {
        prompt,
        options,
        correct,
        explanation,
        ..
    } = &item.exercise
    {
        if *correct >= options.len() {
            errors.push(PedagogyError::InvalidCorrectIndex);
        } else {
            let answer_text = options[*correct].text.trim().to_lowercase();
            if answer_text.chars().count() >= 3 && prompt.text.to_lowercase().contains(&answer_text)
            {
                errors.push(PedagogyError::AnswerLeakedInPrompt(
                    options[*correct].text.clone(),
                ));
            }
        }
        let mut seen = BTreeSet::new();
        for opt in options {
            let norm = opt.text.trim().to_lowercase();
            if !seen.insert(norm) {
                errors.push(PedagogyError::DuplicateOption(opt.text.clone()));
            }
        }
        if let Some(exp) = explanation {
            let words = exp.split_whitespace().count();
            if words >= 40 {
                errors.push(PedagogyError::ExplanationTooLong { words });
            }
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Record stored in the quarantine queue after failing accuracy checks (LORE-BUILD.md §9.8).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct QuarantineEntry {
    pub item_id: String,
    pub attempts: u32,
    pub reasons: Vec<String>,
}

/// Outcome of running an authored item through the full accuracy gate.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum GateOutcome {
    Published { item_id: String, proof: ProofBadge },
    Quarantined(QuarantineEntry),
}

/// Execute double-key check, pedagogy lint, and sceptical fact-check.
/// Any failure returns `Quarantined` with structured reviewer notes.
pub fn run_accuracy_gate(
    item: &AuthoredItem,
    chunks: &[SourceChunk],
    checker: &dyn FactChecker,
    attempts: u32,
) -> GateOutcome {
    let id = exercise_id(&item.exercise).to_string();
    let mut reasons = Vec::new();

    if let Err(ped_errs) = lint_pedagogy(item) {
        for err in ped_errs {
            reasons.push(format!("pedagogy: {err:?}"));
        }
    }

    let chunk_map: BTreeMap<&str, &SourceChunk> =
        chunks.iter().map(|c| (c.id.as_str(), c)).collect();

    for claim in &item.claims {
        let cited: Vec<&SourceChunk> = claim
            .chunk_ids
            .iter()
            .filter_map(|cid| chunk_map.get(cid.as_str()).copied())
            .collect();
        match checker.verify(claim, &cited) {
            FactVerdict::Supported => {}
            FactVerdict::Unsupported => {
                reasons.push(format!("fact-check unsupported: {}", claim.text));
            }
            FactVerdict::Contradicted => {
                reasons.push(format!("fact-check contradicted: {}", claim.text));
            }
        }
    }

    if reasons.is_empty() {
        GateOutcome::Published {
            item_id: id,
            proof: ProofBadge::Sourced,
        }
    } else {
        GateOutcome::Quarantined(QuarantineEntry {
            item_id: id,
            attempts,
            reasons,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{SourceMeta, chunk_document};
    use lore_core::{Choice, Prompt, TrustTier};

    fn fixture_chunks() -> Vec<SourceChunk> {
        let mut all = chunk_document(
            &SourceMeta {
                prefix: "jp",
                url: "https://www.edrdg.org/wiki/index.php/JMdict-EDICT_Dictionary_Project",
                title: "JMdict",
                licence: "CC BY-SA 4.0",
                fetched_at: "2026-12-20",
                trust_tier: TrustTier::Official,
            },
            "konnichiwa is the standard daytime Japanese greeting meaning hello.",
            400,
        );
        all.extend(chunk_document(
            &SourceMeta {
                prefix: "rust",
                url: "https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html",
                title: "The Rust Book",
                licence: "Apache-2.0 OR MIT",
                fetched_at: "2026-12-20",
                trust_tier: TrustTier::Official,
            },
            "Each value in Rust has an owner. There can only be one owner at a time. When the owner goes out of scope the value will be dropped.",
            400,
        ));
        all.extend(chunk_document(
            &SourceMeta {
                prefix: "ws",
                url: "https://www.wireshark.org/docs/wsug_html_chunked/",
                title: "Wireshark User's Guide",
                licence: "GPL-2.0-or-later",
                fetched_at: "2026-12-20",
                trust_tier: TrustTier::Official,
            },
            "Wireshark display filter tcp.port == 80 matches packets with source or destination TCP port 80.",
            400,
        ));
        all
    }

    #[test]
    fn known_good_japanese_rust_and_wireshark_items_pass_gate() {
        let chunks = fixture_chunks();
        let checker = StrictLexicalFactChecker;

        let items = vec![
            AuthoredItem {
                exercise: Exercise::MultipleChoice {
                    id: "jp-good".into(),
                    prompt: Prompt {
                        text: "Which greeting is used during the daytime?".into(),
                        sub: None,
                        pronunciation: None,
                    },
                    options: vec![
                        Choice::new("konnichiwa"),
                        Choice::new("konbanwa"),
                        Choice::new("ohayou"),
                    ],
                    correct: 0,
                    explanation: Some("konnichiwa is the standard daytime greeting.".into()),
                },
                claims: vec![Claim {
                    text: "konnichiwa is the standard daytime greeting meaning hello".into(),
                    chunk_ids: vec!["jp-1".into()],
                }],
                primary_answer: Answer::Choice(0),
                secondary_answer: Answer::Choice(0),
                explanation_card: Some("Use konnichiwa during the day.".into()),
            },
            AuthoredItem {
                exercise: Exercise::MultipleChoice {
                    id: "rust-good".into(),
                    prompt: Prompt {
                        text: "How many owners can a Rust value have at once?".into(),
                        sub: None,
                        pronunciation: None,
                    },
                    options: vec![
                        Choice::new("One"),
                        Choice::new("Two"),
                        Choice::new("Unlimited"),
                    ],
                    correct: 0,
                    explanation: Some("Each value has one owner at a time.".into()),
                },
                claims: vec![Claim {
                    text: "Each value in Rust has one owner at a time".into(),
                    chunk_ids: vec!["rust-1".into()],
                }],
                primary_answer: Answer::Choice(0),
                secondary_answer: Answer::Choice(0),
                explanation_card: None,
            },
            AuthoredItem {
                exercise: Exercise::TypeAnswer {
                    id: "ws-good".into(),
                    prompt: Prompt {
                        text: "Write the Wireshark display filter for TCP port 80".into(),
                        sub: None,
                        pronunciation: None,
                    },
                    accept: vec!["tcp.port == 80".into()],
                    explanation: Some("Matches source or destination port 80.".into()),
                },
                claims: vec![Claim {
                    text:
                        "Wireshark display filter tcp.port == 80 matches packets with TCP port 80"
                            .into(),
                    chunk_ids: vec!["ws-1".into()],
                }],
                primary_answer: Answer::Text("tcp.port == 80".into()),
                secondary_answer: Answer::Text("tcp.port == 80".into()),
                explanation_card: None,
            },
        ];

        for item in items {
            let outcome = run_accuracy_gate(&item, &chunks, &checker, 1);
            assert!(
                matches!(
                    outcome,
                    GateOutcome::Published {
                        proof: ProofBadge::Sourced,
                        ..
                    }
                ),
                "expected Published, got {outcome:?}"
            );
        }
    }

    #[test]
    fn planted_false_and_contradicted_claims_are_quarantined() {
        let chunks = fixture_chunks();
        let checker = StrictLexicalFactChecker;

        // 1. Contradicted claim (polarity flip).
        let contradicted = AuthoredItem {
            exercise: Exercise::TypeAnswer {
                id: "rust-bad-contradiction".into(),
                prompt: Prompt {
                    text: "When is a Rust value dropped?".into(),
                    sub: None,
                    pronunciation: None,
                },
                accept: vec!["out of scope".into()],
                explanation: None,
            },
            claims: vec![Claim {
                text: "A Rust value is never dropped when the owner goes out of scope".into(),
                chunk_ids: vec!["rust-1".into()],
            }],
            primary_answer: Answer::Text("out of scope".into()),
            secondary_answer: Answer::Text("out of scope".into()),
            explanation_card: None,
        };
        assert!(matches!(
            run_accuracy_gate(&contradicted, &chunks, &checker, 3),
            GateOutcome::Quarantined(_)
        ));

        // 2. Unsupported fabricated claim.
        let fabricated = AuthoredItem {
            exercise: Exercise::TypeAnswer {
                id: "ws-bad-unsupported".into(),
                prompt: Prompt {
                    text: "Which filter checks quantum packets?".into(),
                    sub: None,
                    pronunciation: None,
                },
                accept: vec!["quantum.teleport".into()],
                explanation: None,
            },
            claims: vec![Claim {
                text: "quantum.teleport encrypts Ethernet frames using satellite lasers".into(),
                chunk_ids: vec!["ws-1".into()],
            }],
            primary_answer: Answer::Text("quantum.teleport".into()),
            secondary_answer: Answer::Text("quantum.teleport".into()),
            explanation_card: None,
        };
        assert!(matches!(
            run_accuracy_gate(&fabricated, &chunks, &checker, 3),
            GateOutcome::Quarantined(_)
        ));
    }

    #[test]
    fn pedagogy_lint_catches_double_key_leak_and_word_count() {
        let bad = AuthoredItem {
            exercise: Exercise::MultipleChoice {
                id: "bad-ped".into(),
                prompt: Prompt {
                    text: "Which word means hello? Hint: konnichiwa".into(),
                    sub: None,
                    pronunciation: None,
                },
                options: vec![Choice::new("konnichiwa"), Choice::new("konnichiwa")],
                correct: 0,
                explanation: None,
            },
            claims: vec![],
            primary_answer: Answer::Choice(0),
            secondary_answer: Answer::Choice(1),
            explanation_card: Some(vec!["word"; 45].join(" ")),
        };
        let errs = lint_pedagogy(&bad).expect_err("must fail pedagogy lint");
        assert!(errs.contains(&PedagogyError::DoubleKeyMismatch));
        assert!(errs.contains(&PedagogyError::MissingCitations));
        assert!(errs.contains(&PedagogyError::ExplanationTooLong { words: 45 }));
        assert!(
            errs.iter()
                .any(|e| matches!(e, PedagogyError::DuplicateOption(_)))
        );
        assert!(
            errs.iter()
                .any(|e| matches!(e, PedagogyError::AnswerLeakedInPrompt(_)))
        );
    }

    #[test]
    fn author_system_prompt_always_includes_universal_pronunciation_rule() {
        let prompt = build_author_system_prompt("Arabic greetings", "English");
        assert!(prompt.contains(lore_core::PRONUNCIATION_SYSTEM_RULE));
        assert!(prompt.contains(lore_core::PRACTICAL_AND_FILE_FORMATS_RULE));
        assert!(prompt.contains(lore_core::VIDEO_SNIPPET_RULE));
        assert!(prompt.contains("Arabic greetings"));
        assert!(prompt.contains("English"));
    }
}
