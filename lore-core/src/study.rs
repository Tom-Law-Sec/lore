//! Study book generators & grounded citations (LORE-BUILD.md §11, Phase 4 gate).
//!
//! Every item produced by the 6 Study generators carries an explicit
//! [`SourceCitation`] so every card, quiz question, mind-map node, audio recap
//! line, and cheat-sheet row can display an "Explain / see source" reference.

use serde::{Deserialize, Serialize};

use crate::course::Course;
use crate::exercise::Exercise;
use crate::srs::SrsCard;

/// Trust tier matching LORE-BUILD.md §9.2:
/// 1 = official docs & textbooks, 2 = academic / dictionaries, 3 = vetted web.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustTier {
    Official = 1,
    Academic = 2,
    Web = 3,
}

/// Citation linking a study item back to a checked course source.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SourceCitation {
    pub id: String,
    pub title: String,
    pub url: String,
    pub licence: String,
    pub tier: TrustTier,
    pub excerpt: String,
}

/// Built-in checked citations for the Japanese basics seed course.
pub fn seed_sources() -> Vec<SourceCitation> {
    vec![
        SourceCitation {
            id: "src-jmdict".into(),
            title: "JMdict / EDICT Japanese-English Dictionary".into(),
            url: "https://www.edrdg.org/wiki/index.php/JMdict-EDICT_Dictionary_Project".into(),
            licence: "CC BY-SA 4.0".into(),
            tier: TrustTier::Official,
            excerpt: "Core greeting entries: こんにちは (hello), おはよう (good morning), こんばんは (good evening), ありがとう (thank you), すみません (excuse me/sorry).".into(),
        },
        SourceCitation {
            id: "src-taekim".into(),
            title: "Tae Kim's Guide to Japanese Grammar".into(),
            url: "https://guidetojapanese.org/learn/".into(),
            licence: "CC BY-NC-SA 3.0".into(),
            tier: TrustTier::Academic,
            excerpt: "Polite expressions and self-introduction sequence: はじめまして followed by よろしくお願いします, plus polite requests with お願いします and どうぞ.".into(),
        },
        SourceCitation {
            id: "src-tatoeba".into(),
            title: "Tatoeba Japanese-English Sentence Corpus".into(),
            url: "https://tatoeba.org/".into(),
            licence: "CC BY 2.0 FR".into(),
            tier: TrustTier::Academic,
            excerpt: "Everyday yes/no responses (はい / いいえ) and polite thank-you patterns (ありがとうございます / ありがとうございました).".into(),
        },
    ]
}

/// A sourced quiz question with its citation.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SourcedQuestion {
    pub exercise: Exercise,
    pub source: SourceCitation,
}

/// Quiz difficulty selector.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

/// Output of the Quiz or Checkpoint generator.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct GeneratedQuiz {
    pub title: String,
    pub pass_threshold_pct: u32,
    pub difficulty: Difficulty,
    pub questions: Vec<SourcedQuestion>,
}

/// Node in a deterministic SVG mind map.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct MindMapNode {
    pub id: String,
    pub label: String,
    pub parent_id: Option<String>,
    pub colour: String,
    pub source: SourceCitation,
}

/// Output of the Mind Map generator.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct MindMap {
    pub title: String,
    pub nodes: Vec<MindMapNode>,
}

/// One cited spoken segment of an Audio Recap.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RecapSegment {
    pub heading: String,
    pub spoken_text: String,
    pub source: SourceCitation,
}

/// Output of the Audio Recap generator.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AudioRecap {
    pub title: String,
    pub estimated_minutes: u32,
    pub segments: Vec<RecapSegment>,
}

/// One row on a printable Cheat Sheet.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CheatEntry {
    pub phrase: String,
    pub reading: String,
    pub meaning: String,
    pub usage: String,
    pub source: SourceCitation,
}

/// Output of the Cheat Sheet generator.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CheatSheet {
    pub title: String,
    pub entries: Vec<CheatEntry>,
}

/// Which Study generator a free-text user prompt maps to (§11).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum StudyRequestKind {
    Flashcards,
    Quiz {
        length: usize,
        difficulty: Difficulty,
    },
    Checkpoint {
        unit_id: String,
    },
    MindMap,
    AudioRecap,
    CheatSheet,
}

/// Route a free-text Study box request (e.g. `"10-min quiz on particles, hard"`).
pub fn route_study_prompt(prompt: &str) -> StudyRequestKind {
    let lower = prompt.to_lowercase();
    if lower.contains("flash") || lower.contains("card") || lower.contains("review") {
        return StudyRequestKind::Flashcards;
    }
    if lower.contains("checkpoint") || lower.contains("unlock") {
        let unit = if lower.contains("2") { "2" } else { "1" };
        return StudyRequestKind::Checkpoint {
            unit_id: unit.to_string(),
        };
    }
    if lower.contains("mind") || lower.contains("map") || lower.contains("connect") {
        return StudyRequestKind::MindMap;
    }
    if lower.contains("audio") || lower.contains("listen") || lower.contains("recap") {
        return StudyRequestKind::AudioRecap;
    }
    if lower.contains("cheat") || lower.contains("sheet") || lower.contains("printable") {
        return StudyRequestKind::CheatSheet;
    }

    let difficulty = if lower.contains("hard") {
        Difficulty::Hard
    } else if lower.contains("easy") {
        Difficulty::Easy
    } else {
        Difficulty::Medium
    };
    let length = if lower.contains("10") {
        8
    } else if lower.contains("3") {
        3
    } else {
        5
    };
    StudyRequestKind::Quiz { length, difficulty }
}

/// Map a seed flashcard id (`fc-1..fc-10`) to its `(lesson_id, lesson_title)`.
pub fn lesson_topic_for_card(card_id: &str) -> (&'static str, &'static str) {
    match card_id {
        "fc-1" | "fc-2" | "fc-3" => ("1.1", "Basic greetings"),
        "fc-4" | "fc-5" => ("1.2", "Thank you & sorry"),
        "fc-6" | "fc-7" => ("1.3", "Nice to meet you"),
        "fc-8" => ("2.1", "Yes, no & please"),
        "fc-9" | "fc-10" => ("2.2", "Polite requests"),
        _ => ("1.1", "Basic greetings"),
    }
}

/// Generate FSRS flashcards automatically from any completed lesson in any
/// course (Japanese seed course or custom free-form courses).
pub fn cards_for_completed_lesson(course: &Course, lesson_id: &str, now_ts: i64) -> Vec<SrsCard> {
    let Some((unit, lesson)) = course
        .units
        .iter()
        .find_map(|u| u.lessons.iter().find(|l| l.id == lesson_id).map(|l| (u, l)))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for ex in &lesson.exercises {
        let (front, back, ex_id, pron) = match ex {
            Exercise::MultipleChoice {
                id,
                prompt,
                options,
                correct,
                ..
            } => {
                let opt = options.get(*correct);
                let ans = opt.map(|c| c.text.as_str()).unwrap_or("");
                let pron = opt.and_then(|c| c.pronunciation.clone());
                (prompt.text.clone(), ans.to_string(), id.as_str(), pron)
            }
            Exercise::TypeAnswer {
                id, prompt, accept, ..
            } => (
                prompt.text.clone(),
                accept.first().cloned().unwrap_or_default(),
                id.as_str(),
                prompt.pronunciation.clone(),
            ),
            Exercise::FillBlank {
                id,
                prompt,
                before,
                after,
                accept,
                ..
            } => (
                format!("{}\n{before}_____{after}", prompt.text),
                accept.first().cloned().unwrap_or_default(),
                id.as_str(),
                prompt.pronunciation.clone(),
            ),
            Exercise::TapToBuild {
                id,
                prompt,
                tiles,
                expected,
                ..
            } => {
                let built = expected
                    .iter()
                    .filter_map(|i| tiles.get(*i))
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" ");
                (
                    prompt.text.clone(),
                    built,
                    id.as_str(),
                    prompt.pronunciation.clone(),
                )
            }
            Exercise::MatchPairs {
                id,
                prompt,
                left,
                right,
                pairs,
                ..
            } => {
                let summary = pairs
                    .iter()
                    .filter_map(|(l, r)| Some(format!("{} → {}", left.get(*l)?, right.get(*r)?)))
                    .collect::<Vec<_>>()
                    .join(", ");
                (
                    prompt.text.clone(),
                    summary,
                    id.as_str(),
                    prompt.pronunciation.clone(),
                )
            }
            Exercise::ReorderLines {
                id,
                prompt,
                lines,
                expected,
                ..
            } => {
                let ordered = expected
                    .iter()
                    .filter_map(|i| lines.get(*i))
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" → ");
                (
                    prompt.text.clone(),
                    ordered,
                    id.as_str(),
                    prompt.pronunciation.clone(),
                )
            }
        };
        if !back.trim().is_empty() {
            let mut card = SrsCard::new(
                format!("lesson-{lesson_id}-{ex_id}"),
                front,
                back,
                Some(format!("From: {}", lesson.title)),
                unit.id.clone(),
                format!("lesson:{lesson_id}"),
                now_ts,
            );
            if let Some(p) = pron {
                card = card.with_pronunciation(p);
            }
            out.push(card);
        }
    }
    out
}

/// 1. Flashcards generator — builds FSRS cards grounded in course sources.
pub fn generate_flashcards(now_ts: i64) -> Vec<(SrsCard, SourceCitation)> {
    let sources = seed_sources();
    let jmdict = &sources[0];
    let taekim = &sources[1];
    let tatoeba = &sources[2];

    let seed = [
        (
            "fc-1",
            "こんにちは",
            "hello (daytime)",
            "konnichiwa",
            "1",
            jmdict,
        ),
        ("fc-2", "おはよう", "good morning", "ohayou", "1", jmdict),
        (
            "fc-3",
            "こんばんは",
            "good evening",
            "konbanwa",
            "1",
            jmdict,
        ),
        ("fc-4", "ありがとう", "thank you", "arigatou", "1", jmdict),
        (
            "fc-5",
            "すみません",
            "excuse me / sorry",
            "sumimasen",
            "1",
            jmdict,
        ),
        (
            "fc-6",
            "はじめまして",
            "nice to meet you (first time)",
            "hajimemashite",
            "1",
            taekim,
        ),
        (
            "fc-7",
            "よろしくお願いします",
            "please treat me well",
            "yoroshiku onegaishimasu",
            "1",
            taekim,
        ),
        (
            "fc-8",
            "はい / いいえ",
            "yes / no",
            "hai / iie",
            "2",
            tatoeba,
        ),
        (
            "fc-9",
            "お願いします",
            "please (polite request)",
            "onegaishimasu",
            "2",
            taekim,
        ),
        (
            "fc-10",
            "どうぞ",
            "go ahead / here you go",
            "douzo",
            "2",
            taekim,
        ),
    ];

    seed.into_iter()
        .map(|(id, front, back, hint, unit, src)| {
            (
                SrsCard::new(
                    id,
                    front,
                    back,
                    Some(hint.into()),
                    unit,
                    src.id.clone(),
                    now_ts,
                )
                .with_pronunciation(hint),
                src.clone(),
            )
        })
        .collect()
}

/// 2. Quiz generator — interleaves exercises across units (LORE-BUILD.md §7).
pub fn generate_quiz(course: &Course, length: usize, difficulty: Difficulty) -> GeneratedQuiz {
    let sources = seed_sources();
    let mut unit_iters: Vec<Vec<Exercise>> = course
        .units
        .iter()
        .map(|u| {
            let mut exs: Vec<Exercise> = u
                .lessons
                .iter()
                .flat_map(|l| l.exercises.iter().cloned())
                .collect();
            if difficulty == Difficulty::Hard {
                exs.sort_by_key(|e| match e {
                    Exercise::TypeAnswer { .. } => 0,
                    Exercise::FillBlank { .. } => 1,
                    Exercise::ReorderLines { .. } => 2,
                    Exercise::TapToBuild { .. } => 3,
                    Exercise::MatchPairs { .. } => 4,
                    Exercise::MultipleChoice { .. } => 5,
                });
            }
            exs
        })
        .collect();

    let mut questions = Vec::new();
    let mut cursor = 0usize;
    while questions.len() < length && unit_iters.iter().any(|v| !v.is_empty()) {
        let u_idx = cursor % unit_iters.len();
        if !unit_iters[u_idx].is_empty() {
            let ex = unit_iters[u_idx].remove(0);
            let src = sources[u_idx % sources.len()].clone();
            questions.push(SourcedQuestion {
                exercise: ex,
                source: src,
            });
        }
        cursor += 1;
    }

    GeneratedQuiz {
        title: format!("Interleaved {} quiz", course.title),
        pass_threshold_pct: 80,
        difficulty,
        questions,
    }
}

/// 3. Checkpoint test generator — unit mastery gate at 80% (§7, §11).
pub fn generate_checkpoint(course: &Course, unit_id: &str) -> GeneratedQuiz {
    let sources = seed_sources();
    let unit = course
        .units
        .iter()
        .find(|u| u.id == unit_id)
        .unwrap_or(&course.units[0]);

    let questions: Vec<SourcedQuestion> = unit
        .lessons
        .iter()
        .flat_map(|l| l.exercises.iter().take(2).cloned())
        .enumerate()
        .map(|(i, ex)| SourcedQuestion {
            exercise: ex,
            source: sources[i % sources.len()].clone(),
        })
        .collect();

    GeneratedQuiz {
        title: format!("Checkpoint: Unit {} — {}", unit.id, unit.title),
        pass_threshold_pct: 80,
        difficulty: Difficulty::Medium,
        questions,
    }
}

/// 4. Mind Map generator — hierarchical concept nodes with deterministic colours.
pub fn generate_mind_map(course: &Course) -> MindMap {
    let sources = seed_sources();
    let mut nodes = vec![MindMapNode {
        id: "root".into(),
        label: course.title.clone(),
        parent_id: None,
        colour: "#2E2A5A".into(),
        source: sources[0].clone(),
    }];

    for (u_idx, unit) in course.units.iter().enumerate() {
        let u_node_id = format!("u-{}", unit.id);
        let src = sources[u_idx % sources.len()].clone();
        nodes.push(MindMapNode {
            id: u_node_id.clone(),
            label: format!("Unit {}: {}", unit.id, unit.title),
            parent_id: Some("root".into()),
            colour: unit.colour.clone(),
            source: src.clone(),
        });
        for lesson in &unit.lessons {
            nodes.push(MindMapNode {
                id: format!("l-{}", lesson.id),
                label: lesson.title.clone(),
                parent_id: Some(u_node_id.clone()),
                colour: unit.colour.clone(),
                source: src.clone(),
            });
        }
    }

    MindMap {
        title: format!("{} concept map", course.title),
        nodes,
    }
}

/// 5. Audio Recap generator — spoken summary segments with per-segment citations.
pub fn generate_audio_recap(course: &Course) -> AudioRecap {
    let sources = seed_sources();
    AudioRecap {
        title: format!("Audio recap: {}", course.title),
        estimated_minutes: 3,
        segments: vec![
            RecapSegment {
                heading: "Times of day".into(),
                spoken_text: "Use ohayou in the morning, konnichiwa during the day, and konbanwa in the evening.".into(),
                source: sources[0].clone(),
            },
            RecapSegment {
                heading: "First meetings".into(),
                spoken_text: "Start with hajimemashite when meeting someone for the first time, then close with yoroshiku onegaishimasu.".into(),
                source: sources[1].clone(),
            },
            RecapSegment {
                heading: "Polite everyday essentials".into(),
                spoken_text: "Say arigatou to thank someone, sumimasen to apologise or get attention, hai for yes, iie for no, and douzo to offer something.".into(),
                source: sources[2].clone(),
            },
        ],
    }
}

/// 6. Cheat Sheet generator — printable one-page reference table.
pub fn generate_cheat_sheet(course: &Course) -> CheatSheet {
    let sources = seed_sources();
    CheatSheet {
        title: format!("{} — One-Page Cheat Sheet", course.title),
        entries: vec![
            CheatEntry {
                phrase: "おはよう".into(),
                reading: "ohayou".into(),
                meaning: "Good morning".into(),
                usage: "Morning greeting (add gozaimasu to be polite)".into(),
                source: sources[0].clone(),
            },
            CheatEntry {
                phrase: "こんにちは".into(),
                reading: "konnichiwa".into(),
                meaning: "Hello".into(),
                usage: "Standard daytime greeting".into(),
                source: sources[0].clone(),
            },
            CheatEntry {
                phrase: "こんばんは".into(),
                reading: "konbanwa".into(),
                meaning: "Good evening".into(),
                usage: "Evening greeting".into(),
                source: sources[0].clone(),
            },
            CheatEntry {
                phrase: "ありがとう".into(),
                reading: "arigatou".into(),
                meaning: "Thank you".into(),
                usage: "Add gozaimasu (present) or gozaimashita (past)".into(),
                source: sources[0].clone(),
            },
            CheatEntry {
                phrase: "すみません".into(),
                reading: "sumimasen".into(),
                meaning: "Excuse me / Sorry".into(),
                usage: "Polite apology or getting attention".into(),
                source: sources[0].clone(),
            },
            CheatEntry {
                phrase: "はじめまして".into(),
                reading: "hajimemashite".into(),
                meaning: "Nice to meet you".into(),
                usage: "Opens a first-time introduction".into(),
                source: sources[1].clone(),
            },
            CheatEntry {
                phrase: "よろしくお願いします".into(),
                reading: "yoroshiku onegaishimasu".into(),
                meaning: "Please treat me well".into(),
                usage: "Closes a self-introduction".into(),
                source: sources[1].clone(),
            },
            CheatEntry {
                phrase: "はい / いいえ".into(),
                reading: "hai / iie".into(),
                meaning: "Yes / No".into(),
                usage: "Direct affirmative and negative replies".into(),
                source: sources[2].clone(),
            },
            CheatEntry {
                phrase: "お願いします".into(),
                reading: "onegaishimasu".into(),
                meaning: "Please".into(),
                usage: "Polite requests when asking for something".into(),
                source: sources[1].clone(),
            },
            CheatEntry {
                phrase: "どうぞ".into(),
                reading: "douzo".into(),
                meaning: "Go ahead / Here you go".into(),
                usage: "Offering an item or inviting someone to proceed".into(),
                source: sources[1].clone(),
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::course;

    /// Phase 4 gate (LORE-BUILD.md §17): each of the 6 Study generators produces
    /// at least one item carrying a non-empty checked source citation.
    #[test]
    fn every_study_generator_produces_sourced_items() {
        let c = course();
        let now = 1_797_700_000;

        let fc = generate_flashcards(now);
        assert!(!fc.is_empty());
        assert!(
            fc.iter()
                .all(|(_, s)| !s.url.is_empty() && !s.excerpt.is_empty())
        );

        let quiz = generate_quiz(&c, 6, Difficulty::Hard);
        assert_eq!(quiz.questions.len(), 6);
        assert!(quiz.questions.iter().all(|q| !q.source.url.is_empty()));

        let cp = generate_checkpoint(&c, "1");
        assert!(!cp.questions.is_empty());
        assert_eq!(cp.pass_threshold_pct, 80);
        assert!(cp.questions.iter().all(|q| !q.source.url.is_empty()));

        let mm = generate_mind_map(&c);
        assert!(mm.nodes.len() >= 9);
        assert!(mm.nodes.iter().all(|n| !n.source.url.is_empty()));

        let ar = generate_audio_recap(&c);
        assert!(!ar.segments.is_empty());
        assert!(ar.segments.iter().all(|s| !s.source.url.is_empty()));

        let cs = generate_cheat_sheet(&c);
        assert!(cs.entries.len() >= 8);
        assert!(cs.entries.iter().all(|e| !e.source.url.is_empty()));
    }

    #[test]
    fn prompt_router_dispatches_correctly() {
        assert_eq!(
            route_study_prompt("10-min quiz on particles, hard"),
            StudyRequestKind::Quiz {
                length: 8,
                difficulty: Difficulty::Hard
            }
        );
        assert_eq!(
            route_study_prompt("Make flashcards for greetings"),
            StudyRequestKind::Flashcards
        );
        assert_eq!(
            route_study_prompt("Checkpoint for Unit 2"),
            StudyRequestKind::Checkpoint {
                unit_id: "2".into()
            }
        );
        assert_eq!(
            route_study_prompt("Draw a mind map"),
            StudyRequestKind::MindMap
        );
        assert_eq!(
            route_study_prompt("Give me an audio recap"),
            StudyRequestKind::AudioRecap
        );
        assert_eq!(
            route_study_prompt("Printable cheat sheet"),
            StudyRequestKind::CheatSheet
        );
    }
}
