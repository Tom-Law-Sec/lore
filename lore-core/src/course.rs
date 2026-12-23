//! Seed course (Phase 2 plan §4): a hand-written 2-unit Japanese-basics course.
//!
//! Shipped as Rust data (Gemini Q1: `const`/static in `lore-core`, keeping
//! `Serialize`/`Deserialize` so the same shape can later come from the
//! generation pipeline). No asset loading, no generation until Phase 5.
//!
//! Structure: a [`Course`] holds [`Unit`]s; each [`Unit`] holds [`Lesson`]s;
//! each [`Lesson`] is a short (~5-min) sequence of [`Exercise`]s. The 6 lessons
//! between them exercise all 6 exercise types (plan §4 type mix). Exact strings
//! are the standard, well-attested greeting phrases; Gemini reviews tone.
//!
//! Content rules (LORE-BUILD.md §7): retrieval first — every lesson is mostly
//! answering; one objective per lesson stated with a Bloom verb.

use serde::{Deserialize, Serialize};

use crate::exercise::{Choice, Exercise, Prompt};
use crate::srs::SrsCard;
use crate::video::VideoSnippet;

/// A single sourced teaching point with matching extracts or curated readings.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub claim: String,
    pub sources: Vec<(String, String)>,
}

/// Stage 1 of every lesson: concise theory card + worked example + optional
/// timestamped video snippet so learners actually learn BEFORE answering questions.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct TeachCard {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Evidence>,
    /// Canonical serialized VisualDiagram, optional for older courses.
    #[serde(default)]
    pub diagram_json: Option<String>,
    pub title: String,
    pub explanation: String,
    #[serde(default)]
    pub example_code_or_phrase: Option<String>,
    #[serde(default)]
    pub key_points: Vec<String>,
    #[serde(default)]
    pub video: Option<VideoSnippet>,
}

/// Stage 3 of a lesson: hands-on practical build/filter/application task.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PracticalTask {
    #[serde(default)]
    pub expected_stdout: Option<String>,
    pub title: String,
    pub instructions: String,
    pub filename: String,
    pub starter_code: String,
    #[serde(default)]
    pub required_tokens: Vec<String>,
    pub success_hint: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PracticalSubmission {
    pub task: PracticalTask,
    pub answer: String,
    #[serde(default)]
    pub run_only: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PracticalFeedback {
    pub passed: bool,
    pub feedback: String,
}

/// One lesson: Stage 1 `teach_cards` -> Stage 2 `exercises` -> Stage 3 `practical`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Lesson {
    /// Unique lesson id, e.g. `"1.1"`.
    pub id: String,
    /// Display title, e.g. `"Basic greetings"`.
    pub title: String,
    /// The single lesson objective, stated with a Bloom verb (plan §4), e.g.
    /// `"produce greetings from memory"`.
    pub objective: String,
    /// Stage 1 theory cards presented before quiz questions.
    #[serde(default)]
    pub teach_cards: Vec<TeachCard>,
    /// Stage 2 retrieval exercises, in presentation order. Non-empty (enforced by test).
    pub exercises: Vec<Exercise>,
    /// Optional Stage 3 hands-on practical task.
    #[serde(default)]
    pub practical: Option<PracticalTask>,
}

/// Lifecycle state of a course unit (supports two-phase async AI generation).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum UnitStatus {
    #[default]
    Ready,
    Building,
    Queued,
    Error,
}

/// Curated external resource attached to a course's Library tab.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CourseLibraryItem {
    pub title: String,
    pub desc: String,
    pub cost: String,
    pub kind: String,
    pub level: String,
    pub url: String,
}

/// One unit: a themed cluster of lessons with a rotating unit colour (plan §12).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    /// Unique unit id, e.g. `"1"`.
    pub id: String,
    /// Display title, e.g. `"Greetings"`.
    pub title: String,
    /// Native-script title or concise subtitle, e.g. `"あいさつ"`.
    pub title_ja: String,
    /// Unit colour as a hex string (plan §12 rotation), e.g. `"#FFB020"`.
    pub colour: String,
    /// Lifecycle state (`ready`, `building`, `queued`, `error`).
    #[serde(default)]
    pub status: UnitStatus,
    /// Concise summary shown while a background unit is being generated.
    #[serde(default)]
    pub summary: String,
    /// The unit's lessons, in order.
    pub lessons: Vec<Lesson>,
}

/// A course: the top-level container of units.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Course {
    /// Unique course id.
    pub id: String,
    /// Display title.
    pub title: String,
    /// Original learner topic prompt (e.g. `"British Empire"`).
    #[serde(default)]
    pub topic: String,
    /// Target starting level (e.g. `"Beginner"`, `"Intermediate"`).
    #[serde(default)]
    pub level: String,
    /// Course-specific curated Library resources generated with the syllabus.
    #[serde(default)]
    pub library_items: Vec<CourseLibraryItem>,
    /// Course-specific kit items generated with the syllabus.
    #[serde(default)]
    pub kit_items: Vec<crate::KitItem>,
    /// The course's units, in order.
    pub units: Vec<Unit>,
}

/// Convenience alias for the prompt stimulus.
fn p(text: &str) -> Prompt {
    Prompt {
        text: text.to_string(),
        sub: None,
        pronunciation: None,
    }
}

/// Convenience alias for a multiple-choice option.
fn c(text: &str) -> Choice {
    Choice {
        text: text.to_string(),
        pronunciation: japanese_romaji(text).map(str::to_string),
    }
}

/// The hand-written Phase 2 seed course (plan §4): 2 units, 6 lessons.
///
/// Unit 1 — Greetings (あいさつ) `#FFB020`; Unit 2 — Daily expressions
/// (毎日の表現) `#14B8A6`. Between them the lessons exercise all 6 exercise
/// types. Returned by value (cheap; the data is small and static).
pub fn course() -> Course {
    enrich_course_with_teaching(Course {
        id: "jp-basics".to_string(),
        title: "Japanese basics".to_string(),
        topic: String::new(),
        level: String::new(),
        library_items: vec![],
        kit_items: vec![],
        units: vec![
            // ------------------------------------------------ Unit 1: Greetings
            Unit {
                id: "1".to_string(),
                title: "Greetings".to_string(),
                title_ja: "あいさつ".to_string(),
                colour: "#FFB020".to_string(),
                status: UnitStatus::Ready,
                summary: String::new(),
                lessons: vec![
                    // ------------------------------------------- Lesson 1.1
                    Lesson {
                        id: "1.1".to_string(),
                        title: "Basic greetings".to_string(),
                        objective: "produce greetings from memory".to_string(),
                        teach_cards: vec![],
                        practical: None,
                        exercises: vec![
                            Exercise::MultipleChoice {
                                id: "1.1-mc-1".to_string(),
                                prompt: p("How do you say 'hello' (daytime)?"),
                                options: vec![
                                    c("こんにちは"),
                                    c("ありがとう"),
                                    c("すみません"),
                                    c("はい"),
                                ],
                                correct: 0,
                                explanation: Some(
                                    "こんにちは (konnichiwa) is the standard daytime greeting."
                                        .to_string(),
                                ),
                            },
                            Exercise::MultipleChoice {
                                id: "1.1-mc-2".to_string(),
                                prompt: p("Which greeting do you use in the morning?"),
                                options: vec![
                                    c("こんばんは"),
                                    c("おはよう"),
                                    c("こんにちは"),
                                    c("どうぞ"),
                                ],
                                correct: 1,
                                explanation: Some(
                                    "おはよう (ohayou) is the morning greeting.".to_string(),
                                ),
                            },
                            Exercise::TypeAnswer {
                                id: "1.1-ta-1".to_string(),
                                prompt: p("Write 'good evening' in Japanese"),
                                accept: vec!["こんばんは".to_string(), "konbanwa".to_string()],
                                explanation: Some(
                                    "こんばんは (konbanwa) is the evening greeting.".to_string(),
                                ),
                            },
                            Exercise::TypeAnswer {
                                id: "1.1-ta-2".to_string(),
                                prompt: p("Write 'hello' in Japanese"),
                                accept: vec!["こんにちは".to_string(), "konnichiwa".to_string()],
                                explanation: Some(
                                    "こんにちは (konnichiwa) is the daytime greeting.".to_string(),
                                ),
                            },
                            Exercise::MatchPairs {
                                id: "1.1-mp-1".to_string(),
                                prompt: p("Match each greeting to its meaning"),
                                left: vec![
                                    "こんにちは".to_string(),
                                    "おはよう".to_string(),
                                    "こんばんは".to_string(),
                                ],
                                right: vec![
                                    "good morning".to_string(),
                                    "good evening".to_string(),
                                    "hello (daytime)".to_string(),
                                ],
                                pairs: vec![(0, 2), (1, 0), (2, 1)],
                                explanation: Some(
                                    "The three core times-of-day greetings.".to_string(),
                                ),
                            },
                        ],
                    },
                    // ------------------------------------------- Lesson 1.2
                    Lesson {
                        id: "1.2".to_string(),
                        title: "Thank you & sorry".to_string(),
                        objective: "use thank-you and apology phrases".to_string(),
                        teach_cards: vec![],
                        practical: None,
                        exercises: vec![
                            Exercise::TapToBuild {
                                id: "1.2-ttb-1".to_string(),
                                prompt: p("Build 'thank you very much' (polite)"),
                                tiles: vec!["ありがとう".to_string(), "ございます".to_string()],
                                expected: vec![0, 1],
                                explanation: Some(
                                    "ありがとう ございます (arigatou gozaimasu).".to_string(),
                                ),
                            },
                            Exercise::FillBlank {
                                id: "1.2-fb-1".to_string(),
                                prompt: p("Complete: 'thank you very much' (past tense)"),
                                before: String::new(),
                                after: " ございました".to_string(),
                                accept: vec!["ありがとう".to_string(), "arigatou".to_string()],
                                explanation: Some(
                                    "ありがとう ございました (arigatou gozaimashita).".to_string(),
                                ),
                            },
                            Exercise::MultipleChoice {
                                id: "1.2-mc-1".to_string(),
                                prompt: p(
                                    "Which do you say to apologise or get someone's attention?",
                                ),
                                options: vec![
                                    c("はい"),
                                    c("ありがとう"),
                                    c("すみません"),
                                    c("こんばんは"),
                                ],
                                correct: 2,
                                explanation: Some(
                                    "すみません (sumimasen) means 'sorry / excuse me'.".to_string(),
                                ),
                            },
                            Exercise::MultipleChoice {
                                id: "1.2-mc-2".to_string(),
                                prompt: p("How do you say 'thank you'?"),
                                options: vec![
                                    c("すみません"),
                                    c("ありがとう"),
                                    c("はい"),
                                    c("どうぞ"),
                                ],
                                correct: 1,
                                explanation: Some(
                                    "ありがとう (arigatou) is 'thank you'.".to_string(),
                                ),
                            },
                            Exercise::MultipleChoice {
                                id: "1.2-mc-3".to_string(),
                                prompt: p("Which phrase means 'excuse me / I'm sorry'?"),
                                options: vec![
                                    c("こんばんは"),
                                    c("すみません"),
                                    c("ありがとう"),
                                    c("おはよう"),
                                ],
                                correct: 1,
                                explanation: Some("すみません (sumimasen).".to_string()),
                            },
                        ],
                    },
                    // ------------------------------------------- Lesson 1.3
                    Lesson {
                        id: "1.3".to_string(),
                        title: "Nice to meet you".to_string(),
                        objective: "exchange a first-meeting greeting".to_string(),
                        teach_cards: vec![],
                        practical: None,
                        exercises: vec![
                            Exercise::ReorderLines {
                                id: "1.3-rl-1".to_string(),
                                prompt: p("Put the first-meeting greeting in the right order"),
                                lines: vec![
                                    "よろしくお願いします".to_string(),
                                    "はじめまして".to_string(),
                                ],
                                expected: vec![1, 0],
                                explanation: Some(
                                    "はじめまして comes first, then よろしくお願いします."
                                        .to_string(),
                                ),
                            },
                            Exercise::TypeAnswer {
                                id: "1.3-ta-1".to_string(),
                                prompt: p("Write 'nice to meet you' in Japanese"),
                                accept: vec![
                                    "はじめまして".to_string(),
                                    "hajimemashite".to_string(),
                                ],
                                explanation: Some("はじめまして (hajimemashite).".to_string()),
                            },
                            Exercise::TypeAnswer {
                                id: "1.3-ta-2".to_string(),
                                prompt: p("Write 'please treat me well' in Japanese"),
                                accept: vec![
                                    "よろしくお願いします".to_string(),
                                    "yoroshiku onegaishimasu".to_string(),
                                ],
                                explanation: Some(
                                    "よろしくお願いします (yoroshiku onegaishimasu).".to_string(),
                                ),
                            },
                            Exercise::MatchPairs {
                                id: "1.3-mp-1".to_string(),
                                prompt: p("Match each phrase to its meaning"),
                                left: vec![
                                    "はじめまして".to_string(),
                                    "よろしくお願いします".to_string(),
                                ],
                                right: vec![
                                    "please treat me well".to_string(),
                                    "nice to meet you".to_string(),
                                ],
                                pairs: vec![(0, 1), (1, 0)],
                                explanation: Some(
                                    "The standard first-meeting sequence.".to_string(),
                                ),
                            },
                            Exercise::MatchPairs {
                                id: "1.3-mp-2".to_string(),
                                prompt: p("Match each phrase to its romaji"),
                                left: vec![
                                    "はじめまして".to_string(),
                                    "よろしくお願いします".to_string(),
                                ],
                                right: vec![
                                    "hajimemashite".to_string(),
                                    "yoroshiku onegaishimasu".to_string(),
                                ],
                                pairs: vec![(0, 0), (1, 1)],
                                explanation: Some("Romaji readings.".to_string()),
                            },
                        ],
                    },
                ],
            },
            // --------------------------------------------- Unit 2: Daily expressions
            Unit {
                id: "2".to_string(),
                title: "Daily expressions".to_string(),
                title_ja: "毎日の表現".to_string(),
                colour: "#14B8A6".to_string(),
                status: UnitStatus::Ready,
                summary: String::new(),
                lessons: vec![
                    // ------------------------------------------- Lesson 2.1
                    Lesson {
                        id: "2.1".to_string(),
                        title: "Yes & no".to_string(),
                        objective: "answer yes/no questions".to_string(),
                        teach_cards: vec![],
                        practical: None,
                        exercises: vec![
                            Exercise::MultipleChoice {
                                id: "2.1-mc-1".to_string(),
                                prompt: p("How do you say 'yes'?"),
                                options: vec![
                                    c("いいえ"),
                                    c("はい"),
                                    c("ありがとう"),
                                    c("すみません"),
                                ],
                                correct: 1,
                                explanation: Some("はい (hai) is 'yes'.".to_string()),
                            },
                            Exercise::MultipleChoice {
                                id: "2.1-mc-2".to_string(),
                                prompt: p("How do you say 'no'?"),
                                options: vec![c("はい"), c("いいえ"), c("どうぞ"), c("こんばんは")],
                                correct: 1,
                                explanation: Some("いいえ (iie) is 'no'.".to_string()),
                            },
                            Exercise::TypeAnswer {
                                id: "2.1-ta-1".to_string(),
                                prompt: p("Write 'yes' in Japanese"),
                                accept: vec!["はい".to_string(), "hai".to_string()],
                                explanation: Some("はい (hai).".to_string()),
                            },
                            Exercise::TypeAnswer {
                                id: "2.1-ta-2".to_string(),
                                prompt: p("Write 'no' in Japanese"),
                                accept: vec!["いいえ".to_string(), "iie".to_string()],
                                explanation: Some("いいえ (iie).".to_string()),
                            },
                            Exercise::TapToBuild {
                                id: "2.1-ttb-1".to_string(),
                                prompt: p("Build 'yes, thank you'"),
                                tiles: vec!["ありがとう".to_string(), "はい".to_string()],
                                expected: vec![1, 0],
                                explanation: Some(
                                    "はい、ありがとう — combining 'yes' with 'thank you'."
                                        .to_string(),
                                ),
                            },
                        ],
                    },
                    // ------------------------------------------- Lesson 2.2
                    Lesson {
                        id: "2.2".to_string(),
                        title: "Please & go ahead".to_string(),
                        objective: "make polite requests".to_string(),
                        teach_cards: vec![],
                        practical: None,
                        exercises: vec![
                            Exercise::FillBlank {
                                id: "2.2-fb-1".to_string(),
                                prompt: p("Complete the polite request: '___ します' (please)"),
                                before: String::new(),
                                after: " します".to_string(),
                                accept: vec!["おねがい".to_string(), "onegai".to_string()],
                                explanation: Some(
                                    "おねがいします (お願いします) — 'please'.".to_string(),
                                ),
                            },
                            Exercise::FillBlank {
                                id: "2.2-fb-2".to_string(),
                                prompt: p("Fill in 'go ahead / here you go' in Japanese"),
                                before: String::new(),
                                after: String::new(),
                                accept: vec!["どうぞ".to_string(), "douzo".to_string()],
                                explanation: Some(
                                    "どうぞ (douzo) — 'go ahead / here you go'.".to_string(),
                                ),
                            },
                            Exercise::ReorderLines {
                                id: "2.2-rl-1".to_string(),
                                prompt: p("Put the polite request in the right order"),
                                lines: vec!["します".to_string(), "おねがい".to_string()],
                                expected: vec![1, 0],
                                explanation: Some(
                                    "おねがい します (お願いします) — 'please'.".to_string(),
                                ),
                            },
                            Exercise::MatchPairs {
                                id: "2.2-mp-1".to_string(),
                                prompt: p("Match each phrase to its meaning"),
                                left: vec!["お願いします".to_string(), "どうぞ".to_string()],
                                right: vec![
                                    "please (polite request)".to_string(),
                                    "go ahead / please".to_string(),
                                ],
                                pairs: vec![(0, 0), (1, 1)],
                                explanation: Some(
                                    "お願いします = please (polite); どうぞ = go ahead / please."
                                        .to_string(),
                                ),
                            },
                            Exercise::MatchPairs {
                                id: "2.2-mp-2".to_string(),
                                prompt: p("Match each phrase to its romaji"),
                                left: vec!["お願いします".to_string(), "どうぞ".to_string()],
                                right: vec!["onegaishimasu".to_string(), "douzo".to_string()],
                                pairs: vec![(0, 0), (1, 1)],
                                explanation: Some("Romaji readings.".to_string()),
                            },
                        ],
                    },
                    // ------------------------------------------- Lesson 2.3
                    Lesson {
                        id: "2.3".to_string(),
                        title: "Mixed review".to_string(),
                        objective: "recall phrases across both units".to_string(),
                        teach_cards: vec![],
                        practical: None,
                        exercises: vec![
                            Exercise::MultipleChoice {
                                id: "2.3-mc-1".to_string(),
                                prompt: p("How do you say 'good morning'?"),
                                options: vec![
                                    c("こんばんは"),
                                    c("おはよう"),
                                    c("こんにちは"),
                                    c("ありがとう"),
                                ],
                                correct: 1,
                                explanation: Some("おはよう (ohayou).".to_string()),
                            },
                            Exercise::TapToBuild {
                                id: "2.3-ttb-1".to_string(),
                                prompt: p("Build 'thank you very much' (polite)"),
                                tiles: vec!["ありがとう".to_string(), "ございます".to_string()],
                                expected: vec![0, 1],
                                explanation: Some(
                                    "ありがとう ございます (arigatou gozaimasu).".to_string(),
                                ),
                            },
                            Exercise::MatchPairs {
                                id: "2.3-mp-1".to_string(),
                                prompt: p("Match each phrase to its meaning"),
                                left: vec![
                                    "はじめまして".to_string(),
                                    "ありがとう".to_string(),
                                    "すみません".to_string(),
                                    "はい".to_string(),
                                ],
                                right: vec![
                                    "nice to meet you".to_string(),
                                    "thank you".to_string(),
                                    "sorry / excuse me".to_string(),
                                    "yes".to_string(),
                                ],
                                pairs: vec![(0, 0), (1, 1), (2, 2), (3, 3)],
                                explanation: Some("A review across both units.".to_string()),
                            },
                            Exercise::FillBlank {
                                id: "2.3-fb-1".to_string(),
                                prompt: p("Complete: 'thank you very much' (past tense)"),
                                before: String::new(),
                                after: " ございました".to_string(),
                                accept: vec!["ありがとう".to_string(), "arigatou".to_string()],
                                explanation: Some(
                                    "ありがとう ございました (arigatou gozaimashita).".to_string(),
                                ),
                            },
                            Exercise::TypeAnswer {
                                id: "2.3-ta-1".to_string(),
                                prompt: p("Write 'please (polite request)' in Japanese"),
                                accept: vec![
                                    "お願いします".to_string(),
                                    "onegaishimasu".to_string(),
                                    "おねがいします".to_string(),
                                ],
                                explanation: Some(
                                    "お願いします (onegaishimasu) — 'please'.".to_string(),
                                ),
                            },
                            Exercise::ReorderLines {
                                id: "2.3-rl-1".to_string(),
                                prompt: p("Put the first-meeting greeting in the right order"),
                                lines: vec![
                                    "よろしくお願いします".to_string(),
                                    "はじめまして".to_string(),
                                ],
                                expected: vec![1, 0],
                                explanation: Some(
                                    "はじめまして comes first, then よろしくお願いします."
                                        .to_string(),
                                ),
                            },
                        ],
                    },
                ],
            },
        ],
    })
}

/// Language-agnostic phonetic pronunciation resolver.
///
/// Prefers an explicit `pronunciation` field supplied by an AI provider or
/// course author (works for Arabic, Mandarin pinyin, Korean romanisation,
/// Cyrillic/Greek transliteration, or phonetic English for non-English native
/// speakers), and falls back to the built-in Japanese romaji table for the seed
/// course. Returns `None` when phonetic reading does not apply (e.g. C++, Rust).
pub fn pronunciation_for(explicit: Option<&str>, text: &str) -> Option<String> {
    if let Some(p) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(p.to_string());
    }
    japanese_romaji(text).map(str::to_string)
}

/// Whether a flashcard may show the reading before the flip: it must read the
/// front (another script, with a Latin answer) without being the answer itself.
pub fn reading_before_flip(front: &str, back: &str, reading: &str) -> bool {
    let foreign = |s: &str| s.chars().any(|c| c.is_alphabetic() && c > '\u{24F}');
    foreign(front) && !foreign(back) && !back.trim().eq_ignore_ascii_case(reading.trim())
}

#[test]
fn readings_show_up_front_unless_they_answer_the_card() {
    assert!(reading_before_flip("こんにちは", "hello", "konnichiwa"));
    assert!(reading_before_flip("Привет", "hi", "privet"));
    assert!(!reading_before_flip("あ", "a", "a"));
    assert!(!reading_before_flip(
        "How do you say hello?",
        "こんにちは",
        "konnichiwa"
    ));
    assert!(!reading_before_flip(
        "次のうち挨拶は？",
        "こんにちは",
        "konnichiwa"
    ));
}

/// Phonetic Latin (romaji) pronunciation for Japanese kana/kanji strings in the
/// seed course and study book. Returns the pronunciation (NOT the English
/// translation), or `None` for non-Japanese / already-Latin text.
pub fn japanese_romaji(text: &str) -> Option<&'static str> {
    let trimmed = text.trim();
    match trimmed {
        "こんにちは" => Some("konnichiwa"),
        "ありがとう" => Some("arigatou"),
        "ありがとうございます" => Some("arigatou gozaimasu"),
        "ありがとうございました" => Some("arigatou gozaimashita"),
        "ございます" => Some("gozaimasu"),
        "ございました" => Some("gozaimashita"),
        "します" => Some("shimasu"),
        "おねがい" => Some("onegai"),
        "すみません" => Some("sumimasen"),
        "はい" => Some("hai"),
        "いいえ" => Some("iie"),
        "おはよう" => Some("ohayou"),
        "こんばんは" => Some("konbanwa"),
        "どうぞ" => Some("douzo"),
        "はじめまして" => Some("hajimemashite"),
        "よろしく" => Some("yoroshiku"),
        "お願いします" | "おねがいします" => Some("onegaishimasu"),
        "よろしくお願いします" => Some("yoroshiku onegaishimasu"),
        "はい / いいえ" => Some("hai / iie"),
        "あいさつ" => Some("aisatsu"),
        "毎日の表現" => Some("mainichi no hyougen"),
        "です" => Some("desu"),
        "わたし" => Some("watashi"),
        _ => None,
    }
}

/// Compact badge metadata `(glyph, short_code, accent_hex)` for the TopBar
/// course switcher pill and dropdown rows.
pub fn course_badge(course_id: &str, title: &str) -> (String, String, &'static str) {
    let id_lower = course_id.to_lowercase();
    let title_lower = title.to_lowercase();
    if id_lower == "jp-basics" || id_lower.contains("japanese") || title_lower.contains("japanese")
    {
        return ("日".to_string(), "JP".to_string(), "#FF5A5F");
    }
    if title_lower.contains("c++") || id_lower.contains("cpp") {
        return ("C+".to_string(), "C++".to_string(), "#14B8A6");
    }
    if title_lower.contains("rust") || id_lower.contains("rust") {
        return ("RS".to_string(), "RS".to_string(), "#FF7A45");
    }
    if title_lower.contains("python") || id_lower.contains("python") {
        return ("PY".to_string(), "PY".to_string(), "#3B82F6");
    }
    if title_lower.contains("wireshark")
        || title_lower.contains("nmap")
        || title_lower.contains("active directory")
        || id_lower.contains("wireshark")
    {
        return ("WS".to_string(), "NET".to_string(), "#7C5CFF");
    }
    let alpha: String = title
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let code = if alpha.is_empty() {
        "LR".to_string()
    } else {
        alpha
    };
    const PALETTE: [&str; 5] = ["#FFB020", "#14B8A6", "#7C5CFF", "#FF7A45", "#3B82F6"];
    let hash = course_id
        .bytes()
        .fold(0usize, |acc, b| acc.wrapping_add(b as usize));
    (code.clone(), code, PALETTE[hash % PALETTE.len()])
}

/// Return `true` only when the course is a Japanese language course.
pub fn is_japanese_course(course_id: &str, title: &str) -> bool {
    let id_lower = course_id.to_lowercase();
    let title_lower = title.to_lowercase();
    id_lower == "jp-basics" || id_lower.contains("japanese") || title_lower.contains("japanese")
}

/// Build a real, playable 2-unit starter course (6 lessons) for any free-form
/// topic requested through onboarding (e.g. `"C++ — Core fundamentals"`).
pub fn build_custom_course(slug: &str, title: &str, summary: &str, level: &str) -> Course {
    let clean_slug = slug.trim();
    let id = if clean_slug.is_empty() {
        "custom-course"
    } else {
        clean_slug
    };
    let clean_title = if title.trim().is_empty() {
        "Custom course"
    } else {
        title.trim()
    };
    let topic_label = clean_title
        .split('—')
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(clean_title);
    let lower = format!("{} {}", id.to_lowercase(), clean_title.to_lowercase());

    // If the learner explicitly requested Japanese, return the full Japanese curriculum.
    if is_japanese_course(id, clean_title) {
        return course();
    }

    // Wrap via enrich_course_with_teaching so every lesson teaches theory + worked examples + video + practical!
    enrich_course_with_teaching(build_custom_course_raw(
        id,
        clean_title,
        topic_label,
        summary,
        level,
        &lower,
    ))
}

fn build_custom_course_raw(
    id: &str,
    clean_title: &str,
    topic_label: &str,
    summary: &str,
    level: &str,
    lower: &str,
) -> Course {
    // C++ real starter curriculum
    if lower.contains("c++") || lower.contains("cpp") {
        return Course {
            id: id.to_string(),
            title: clean_title.to_string(),
            topic: String::new(),
            level: String::new(),
            library_items: vec![],
            kit_items: vec![],
            units: vec![
                Unit {
                    id: format!("{id}-u1"),
                    title: "Core C++ & Types".to_string(),
                    title_ja: format!("{level} path"),
                    colour: "#14B8A6".to_string(),
                    status: UnitStatus::Ready,
                    summary: String::new(),
                    lessons: vec![
                        Lesson {
                            id: format!("{id}-1.1"),
                            title: "Strings, vectors & safety".to_string(),
                            objective: "choose modern C++ standard containers and types".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![
                                Exercise::MultipleChoice {
                                    id: format!("{id}-1.1-mc-1"),
                                    prompt: p("Why prefer std::vector over a raw C array for a dynamic list?"),
                                    options: vec![
                                        c("It manages its own heap memory and knows its size"),
                                        c("It skips all bounds and type checking forever"),
                                        c("It only compiles in C, not C++"),
                                        c("It prevents functions from returning values"),
                                    ],
                                    correct: 0,
                                    explanation: Some("std::vector owns its contiguous heap buffer and frees it automatically on scope exit.".to_string()),
                                },
                                Exercise::TypeAnswer {
                                    id: format!("{id}-1.1-ta-1"),
                                    prompt: p("Which standard container stores a dynamically sized contiguous array?"),
                                    accept: vec!["std::vector".to_string(), "vector".to_string()],
                                    explanation: Some("std::vector<T> is the go-to resizable contiguous sequence container in C++.".to_string()),
                                },
                                Exercise::MatchPairs {
                                    id: format!("{id}-1.1-mp-1"),
                                    prompt: p("Match each C++ type to its job"),
                                    left: vec![
                                        "std::string".to_string(),
                                        "const T&".to_string(),
                                        "bool".to_string(),
                                    ],
                                    right: vec![
                                        "Owns text safely".to_string(),
                                        "Read-only borrow without copy".to_string(),
                                        "True or false flag".to_string(),
                                    ],
                                    pairs: vec![(0, 0), (1, 1), (2, 2)],
                                    explanation: Some("Modern C++ leans on value types (std::string) and const references (const T&).".to_string()),
                                },
                            ],
                        },
                        Lesson {
                            id: format!("{id}-1.2"),
                            title: "References & const".to_string(),
                            objective: "pass objects safely without unnecessary copies".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![
                                Exercise::ReorderLines {
                                    id: format!("{id}-1.2-rl-1"),
                                    prompt: p("Order the parts of a read-only C++ function printing a vector"),
                                    lines: vec![
                                        "    return 0;".to_string(),
                                        "int print_size(const std::vector<int>& v) {".to_string(),
                                        "    std::cout << v.size() << '\\n';".to_string(),
                                        "}".to_string(),
                                    ],
                                    expected: vec![1, 2, 0, 3],
                                    explanation: Some("Passing const std::vector<int>& avoids copying while forbidding accidental mutation.".to_string()),
                                },
                                Exercise::MultipleChoice {
                                    id: format!("{id}-1.2-mc-1"),
                                    prompt: p("What does const mean on `const std::string& name`?"),
                                    options: vec![
                                        c("The function can read name without modifying or copying it"),
                                        c("The string is encrypted at runtime"),
                                        c("The string is deleted immediately after line 1"),
                                        c("The string must be empty"),
                                    ],
                                    correct: 0,
                                    explanation: Some("const enforces read-only access at compile time.".to_string()),
                                },
                            ],
                        },
                        Lesson {
                            id: format!("{id}-1.3"),
                            title: "Compiler flags checkpoint".to_string(),
                            objective: "apply strict warning flags to catch bugs early".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![
                                Exercise::MultipleChoice {
                                    id: format!("{id}-1.3-mc-1"),
                                    prompt: p("Which g++ flag set catches common C++ bugs during compilation?"),
                                    options: vec![
                                        c("-Wall -Wextra -std=c++20"),
                                        c("-O0 --ignore-all"),
                                        c("--no-types"),
                                        c("-disable-warnings"),
                                    ],
                                    correct: 0,
                                    explanation: Some("Enabling -Wall -Wextra catches unused variables, signed/unsigned mismatches, and UB clues.".to_string()),
                                },
                                Exercise::FillBlank {
                                    id: format!("{id}-1.3-fb-1"),
                                    prompt: p("Complete the standard output stream name"),
                                    before: "std::".to_string(),
                                    after: " << \"Hello\\n\";".to_string(),
                                    accept: vec!["cout".to_string()],
                                    explanation: Some("std::cout is the standard character output stream in <iostream>.".to_string()),
                                },
                            ],
                        },
                    ],
                },
                Unit {
                    id: format!("{id}-u2"),
                    title: "Memory, RAII & Modern C++".to_string(),
                    title_ja: "Next steps".to_string(),
                    colour: "#7C5CFF".to_string(),
                    status: UnitStatus::Ready,
                    summary: String::new(),
                    lessons: vec![
                        Lesson {
                            id: format!("{id}-2.1"),
                            title: "Smart pointers & RAII".to_string(),
                            objective: "replace raw new/delete with unique_ptr".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-2.1-mc-1"),
                                prompt: p("Which modern helper allocates a single-owner heap object safely?"),
                                options: vec![
                                    c("std::make_unique<T>(...)"),
                                    c("raw malloc() without free()"),
                                    c("global void* casting"),
                                    c("uninitialized pointer arithmetic"),
                                ],
                                correct: 0,
                                explanation: Some("std::unique_ptr created with std::make_unique frees memory automatically via RAII.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-2.2"),
                            title: "Headers & namespaces".to_string(),
                            objective: "avoid namespace pollution in header files".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-2.2-mc-1"),
                                prompt: p("Why should you avoid `using namespace std;` inside a `.h` header file?"),
                                options: vec![
                                    c("It pollutes the global namespace of every file that includes the header"),
                                    c("It makes the compiler delete standard containers"),
                                    c("Headers cannot contain semicolons"),
                                    c("std:: only exists in Python"),
                                ],
                                correct: 0,
                                explanation: Some("Qualifying std:: in headers prevents surprising name collisions across large projects.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-2.3"),
                            title: "Unit 2 C++ review".to_string(),
                            objective: "verify modern C++ ownership habits".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::TypeAnswer {
                                id: format!("{id}-2.3-ta-1"),
                                prompt: p("Name the C++ principle where constructors acquire and destructors release resources (4 letters)"),
                                accept: vec!["raii".to_string()],
                                explanation: Some("RAII — Resource Acquisition Is Initialization — underpins safe C++ memory and file handling.".to_string()),
                            }],
                        },
                    ],
                },
            ],
        };
    }

    // Rust real starter curriculum
    if lower.contains("rust") {
        return Course {
            id: id.to_string(),
            title: clean_title.to_string(),
            topic: String::new(),
            level: String::new(),
            library_items: vec![],
            kit_items: vec![],
            units: vec![
                Unit {
                    id: format!("{id}-u1"),
                    title: "Ownership & Borrowing".to_string(),
                    title_ja: format!("{level} path"),
                    colour: "#FF7A45".to_string(),
                    status: UnitStatus::Ready,
                    summary: String::new(),
                    lessons: vec![
                        Lesson {
                            id: format!("{id}-1.1"),
                            title: "Moves & single owner".to_string(),
                            objective: "recall Rust's ownership rules".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![
                                Exercise::MultipleChoice {
                                    id: format!("{id}-1.1-mc-1"),
                                    prompt: p("How many owners can a heap-allocated String have at one time in Rust?"),
                                    options: vec![
                                        c("Exactly one owner"),
                                        c("Unlimited simultaneous mutable owners"),
                                        c("Zero owners"),
                                        c("Only inside unsafe blocks"),
                                    ],
                                    correct: 0,
                                    explanation: Some("Each value has one owner; when it leaves scope, Rust drops it automatically.".to_string()),
                                },
                                Exercise::TypeAnswer {
                                    id: format!("{id}-1.1-ta-1"),
                                    prompt: p("Write the symbol syntax for an immutable borrow of a String"),
                                    accept: vec!["&string".to_string(), "&str".to_string(), "&".to_string()],
                                    explanation: Some("`&String` (or `&str`) borrows read-only access without moving ownership.".to_string()),
                                },
                            ],
                        },
                        Lesson {
                            id: format!("{id}-1.2"),
                            title: "Mutable borrows".to_string(),
                            objective: "distinguish &T and &mut T rules".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-1.2-mc-1"),
                                prompt: p("Which borrowing combination is allowed at the same time?"),
                                options: vec![
                                    c("Multiple immutable borrows (&T) OR one mutable borrow (&mut T)"),
                                    c("Two active &mut T references to the same value"),
                                    c("A &mut T alongside an active &T read"),
                                    c("Using a value after it has been dropped"),
                                ],
                                correct: 0,
                                explanation: Some("Aliasing XOR mutability prevents data races at compile time.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-1.3"),
                            title: "Unit 1 checkpoint".to_string(),
                            objective: "apply ownership rules".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::TypeAnswer {
                                id: format!("{id}-1.3-ta-1"),
                                prompt: p("Which keyword allows a binding's value to be changed? (3 letters)"),
                                accept: vec!["mut".to_string()],
                                explanation: Some("Bindings are immutable by default in Rust; `let mut` opts into mutation.".to_string()),
                            }],
                        },
                    ],
                },
                Unit {
                    id: format!("{id}-u2"),
                    title: "Errors & Option/Result".to_string(),
                    title_ja: "Next steps".to_string(),
                    colour: "#14B8A6".to_string(),
                    status: UnitStatus::Ready,
                    summary: String::new(),
                    lessons: vec![
                        Lesson {
                            id: format!("{id}-2.1"),
                            title: "Safer than unwrap()".to_string(),
                            objective: "propagate errors cleanly with ?".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-2.1-mc-1"),
                                prompt: p("What operator propagates a Result error instead of panicking with .unwrap()?"),
                                options: vec![c("?"), c("!!"), c("delete"), c("goto")],
                                correct: 0,
                                explanation: Some("The `?` operator returns Err early to the caller instead of crashing the thread.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-2.2"),
                            title: "Exhaustive match".to_string(),
                            objective: "handle Option variants completely".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MatchPairs {
                                id: format!("{id}-2.2-mp-1"),
                                prompt: p("Match each Option variant to its meaning"),
                                left: vec!["Some(v)".to_string(), "None".to_string()],
                                right: vec!["Value is present".to_string(), "No value present".to_string()],
                                pairs: vec![(0, 0), (1, 1)],
                                explanation: Some("Rust forces you to handle both Some and None — no null pointer surprises.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-2.3"),
                            title: "Unit 2 Rust review".to_string(),
                            objective: "check idiom awareness".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-2.3-mc-1"),
                                prompt: p("Which tool catches idiomatic Rust lints?"),
                                options: vec![c("cargo clippy"), c("rm -rf"), c("curl"), c("chmod")],
                                correct: 0,
                                explanation: Some("cargo clippy checks style, performance, and safety idioms.".to_string()),
                            }],
                        },
                    ],
                },
            ],
        };
    }

    // Python real starter curriculum
    if lower.contains("python") {
        return Course {
            id: id.to_string(),
            title: clean_title.to_string(),
            topic: String::new(),
            level: String::new(),
            library_items: vec![],
            kit_items: vec![],
            units: vec![
                Unit {
                    id: format!("{id}-u1"),
                    title: "Data & Functions".to_string(),
                    title_ja: format!("{level} path"),
                    colour: "#3B82F6".to_string(),
                    status: UnitStatus::Ready,
                    summary: String::new(),
                    lessons: vec![
                        Lesson {
                            id: format!("{id}-1.1"),
                            title: "Functions & type hints".to_string(),
                            objective: "write clear typed Python functions".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::TypeAnswer {
                                id: format!("{id}-1.1-ta-1"),
                                prompt: p("Which keyword defines a function in Python? (3 letters)"),
                                accept: vec!["def".to_string()],
                                explanation: Some("Functions begin with `def name(args) -> ReturnType:`.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-1.2"),
                            title: "Lists & dicts".to_string(),
                            objective: "pick dict vs list for lookups".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-1.2-mc-1"),
                                prompt: p("Which built-in type stores key → value pairs?"),
                                options: vec![c("dict"), c("int"), c("bool"), c("float")],
                                correct: 0,
                                explanation: Some("Dictionaries offer fast O(1) average key lookups.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-1.3"),
                            title: "Unit 1 checkpoint".to_string(),
                            objective: "verify clean exception handling".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-1.3-mc-1"),
                                prompt: p("Why avoid a bare `except:` block?"),
                                options: vec![
                                    c("It swallows unrelated errors like KeyboardInterrupt"),
                                    c("Python forbids try/except completely"),
                                    c("It doubles memory usage"),
                                    c("It deletes your script"),
                                ],
                                correct: 0,
                                explanation: Some("Always catch specific exceptions such as ValueError or KeyError.".to_string()),
                            }],
                        },
                    ],
                },
                Unit {
                    id: format!("{id}-u2"),
                    title: "Testing & Tooling".to_string(),
                    title_ja: "Next steps".to_string(),
                    colour: "#14B8A6".to_string(),
                    status: UnitStatus::Ready,
                    summary: String::new(),
                    lessons: vec![
                        Lesson {
                            id: format!("{id}-2.1"),
                            title: "Assertions".to_string(),
                            objective: "verify behaviour with pytest".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::TypeAnswer {
                                id: format!("{id}-2.1-ta-1"),
                                prompt: p("Which keyword checks that a condition is true in a Python test?"),
                                accept: vec!["assert".to_string()],
                                explanation: Some("`assert add(2, 3) == 5` fails loudly with a clear diff in pytest.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-2.2"),
                            title: "Virtual environments".to_string(),
                            objective: "isolate project packages".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-2.2-mc-1"),
                                prompt: p("Why use a venv per Python project?"),
                                options: vec![
                                    c("To keep dependencies isolated from other projects"),
                                    c("To remove Python from the system"),
                                    c("To disable HTTPS"),
                                    c("To skip writing functions"),
                                ],
                                correct: 0,
                                explanation: Some("Virtual environments prevent conflicting package versions across repos.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-2.3"),
                            title: "Unit 2 review".to_string(),
                            objective: "recall lint tools".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-2.3-mc-1"),
                                prompt: p("Which fast modern linter checks Python style and bugs?"),
                                options: vec![c("ruff"), c("fdisk"), c("ssh"), c("ping")],
                                correct: 0,
                                explanation: Some("ruff replaces multiple slow linters in one fast Rust binary.".to_string()),
                            }],
                        },
                    ],
                },
            ],
        };
    }

    // Cyber / Networking / Wireshark
    if lower.contains("wireshark")
        || lower.contains("nmap")
        || lower.contains("cyber")
        || lower.contains("network")
        || lower.contains("active directory")
        || lower.contains("security")
    {
        return Course {
            id: id.to_string(),
            title: clean_title.to_string(),
            topic: String::new(),
            level: String::new(),
            library_items: vec![],
            kit_items: vec![],
            units: vec![
                Unit {
                    id: format!("{id}-u1"),
                    title: "Packets & Display Filters".to_string(),
                    title_ja: format!("{level} path"),
                    colour: "#7C5CFF".to_string(),
                    status: UnitStatus::Ready,
                    summary: String::new(),
                    lessons: vec![
                        Lesson {
                            id: format!("{id}-1.1"),
                            title: "HTTP & TCP ports".to_string(),
                            objective: "filter TCP port 80 traffic".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::TypeAnswer {
                                id: format!("{id}-1.1-ta-1"),
                                prompt: p("Write the Wireshark display filter for TCP port 80"),
                                accept: vec!["tcp.port == 80".to_string(), "tcp.port==80".to_string()],
                                explanation: Some("`tcp.port == 80` matches packets with source OR destination port 80.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-1.2"),
                            title: "3-way handshake".to_string(),
                            objective: "order TCP connection setup".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::ReorderLines {
                                id: format!("{id}-1.2-rl-1"),
                                prompt: p("Order the TCP 3-way handshake"),
                                lines: vec!["ACK".to_string(), "SYN".to_string(), "SYN-ACK".to_string()],
                                expected: vec![1, 2, 0],
                                explanation: Some("Client sends SYN, server replies SYN-ACK, client confirms with ACK.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-1.3"),
                            title: "Unit 1 checkpoint".to_string(),
                            objective: "distinguish capture vs display filters".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-1.3-mc-1"),
                                prompt: p("Which filter hides packets temporarily without discarding them?"),
                                options: vec![c("Display filter"), c("Firewall drop rule"), c("Disk wipe"), c("ARP flush")],
                                correct: 0,
                                explanation: Some("Display filters refine your view while keeping the full capture intact.".to_string()),
                            }],
                        },
                    ],
                },
                Unit {
                    id: format!("{id}-u2"),
                    title: "Defensive Foundations".to_string(),
                    title_ja: "Next steps".to_string(),
                    colour: "#14B8A6".to_string(),
                    status: UnitStatus::Ready,
                    summary: String::new(),
                    lessons: vec![
                        Lesson {
                            id: format!("{id}-2.1"),
                            title: "Stopping SQL injection".to_string(),
                            objective: "identify parameterized query defence".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-2.1-mc-1"),
                                prompt: p("What is the primary defence against SQL injection?"),
                                options: vec![c("Parameterized queries / prepared statements"), c("Base64 encoding"), c("Hiding the form label"), c("Client-side regex only")],
                                correct: 0,
                                explanation: Some("Parameterized queries separate SQL code from untrusted user input.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-2.2"),
                            title: "Stopping reflected XSS".to_string(),
                            objective: "recall context-aware output escaping".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-2.2-mc-1"),
                                prompt: p("Which defence prevents untrusted text from executing as HTML script?"),
                                options: vec![c("Context-aware HTML escaping"), c("Bigger font size"), c("Turning off TLS"), c("Renaming the URL")],
                                correct: 0,
                                explanation: Some("Escaping `<`, `>`, and quotes ensures browsers display text instead of running scripts.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-2.3"),
                            title: "Lab ethics checkpoint".to_string(),
                            objective: "stay strictly on authorized targets".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-2.3-mc-1"),
                                prompt: p("Which targets are allowed for Lore cybersecurity labs?"),
                                options: vec![c("Only your own disposable isolated lab containers"), c("Any random public website"), c("A classmate's phone"), c("Corporate Wi-Fi")],
                                correct: 0,
                                explanation: Some("Authorized scope only — Lore labs run on local isolated targets.".to_string()),
                            }],
                        },
                    ],
                },
            ],
        };
    }

    // Physics / Math / Science
    if lower.contains("physics")
        || lower.contains("math")
        || lower.contains("calculus")
        || lower.contains("algebra")
        || lower.contains("science")
    {
        return Course {
            id: id.to_string(),
            title: clean_title.to_string(),
            topic: String::new(),
            level: String::new(),
            library_items: vec![],
            kit_items: vec![],
            units: vec![
                Unit {
                    id: format!("{id}-u1"),
                    title: "Forces & Functions".to_string(),
                    title_ja: format!("{level} path"),
                    colour: "#14B8A6".to_string(),
                    status: UnitStatus::Ready,
                    summary: String::new(),
                    lessons: vec![
                        Lesson {
                            id: format!("{id}-1.1"),
                            title: "Net force & motion".to_string(),
                            objective: "apply Newton's second law".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-1.1-mc-1"),
                                prompt: p("Push right = 12 N, friction left = 6 N. What is F_net?"),
                                options: vec![c("+6 N right"), c("+18 N right"), c("0 N"), c("−6 N left")],
                                correct: 0,
                                explanation: Some("F_net = 12 − 6 = +6 N to the right — tap Pip for an interactive force diagram!".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-1.2"),
                            title: "Parabola vertex".to_string(),
                            objective: "identify the anchor point of y = a·x² + c".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::TypeAnswer {
                                id: format!("{id}-1.2-ta-1"),
                                prompt: p("For y = a·x² − 1, what is the y-value at the vertex x = 0?"),
                                accept: vec!["-1".to_string(), "−1".to_string()],
                                explanation: Some("At x = 0, a·0² − 1 = −1 regardless of curvature a.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-1.3"),
                            title: "Unit 1 checkpoint".to_string(),
                            objective: "interpret sine wave frequency".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-1.3-mc-1"),
                                prompt: p("Doubling frequency (f) on a sine wave does what?"),
                                options: vec![c("Packs twice as many cycles into the same interval"), c("Doubles peak height"), c("Flattens the wave to zero"), c("Removes zero-crossings")],
                                correct: 0,
                                explanation: Some("Amplitude sets height; frequency sets repetition rate.".to_string()),
                            }],
                        },
                    ],
                },
                Unit {
                    id: format!("{id}-u2"),
                    title: "Energy & Rates".to_string(),
                    title_ja: "Next steps".to_string(),
                    colour: "#FFB020".to_string(),
                    status: UnitStatus::Ready,
                    summary: String::new(),
                    lessons: vec![
                        Lesson {
                            id: format!("{id}-2.1"),
                            title: "Conservation of energy".to_string(),
                            objective: "connect PE and KE on a pendulum".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-2.1-mc-1"),
                                prompt: p("At the lowest point of a frictionless pendulum swing, which energy peaks?"),
                                options: vec![c("Kinetic energy (KE)"), c("Gravitational potential energy (PE)"), c("Neither — both vanish"), c("Friction heat")],
                                correct: 0,
                                explanation: Some("Stored height energy converts smoothly into motion energy at the bottom.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-2.2"),
                            title: "Exponential anchor".to_string(),
                            objective: "recall y = e^(kx) at x = 0".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::TypeAnswer {
                                id: format!("{id}-2.2-ta-1"),
                                prompt: p("What is e^(k·0) for any real number k?"),
                                accept: vec!["1".to_string()],
                                explanation: Some("Any non-zero base to the power 0 equals 1.".to_string()),
                            }],
                        },
                        Lesson {
                            id: format!("{id}-2.3"),
                            title: "Unit 2 review".to_string(),
                            objective: "compare slope vs curvature".to_string(),
                            teach_cards: vec![],
                            practical: None,
                            exercises: vec![Exercise::MultipleChoice {
                                id: format!("{id}-2.3-mc-1"),
                                prompt: p("In y = m·x + b, which letter controls the steepness?"),
                                options: vec![c("m"), c("b"), c("x"), c("y")],
                                correct: 0,
                                explanation: Some("Slope m sets rise over run; b sets the y-intercept.".to_string()),
                            }],
                        },
                    ],
                },
            ],
        };
    }

    // Generic domain-clean fallback (no dummy "Type 'ready'" or app-UI trivia)
    Course {
        id: id.to_string(),
        title: clean_title.to_string(),
        topic: String::new(),
        level: String::new(),
        library_items: vec![],
        kit_items: vec![],
        units: vec![
            Unit {
                id: format!("{id}-u1"),
                title: "Core foundations".to_string(),
                title_ja: format!("{level} path"),
                colour: "#14B8A6".to_string(),
                status: UnitStatus::Ready,
                summary: String::new(),
                lessons: vec![
                    Lesson {
                        id: format!("{id}-1.1"),
                        title: format!("{topic_label} essentials"),
                        objective: format!("recall the core principles of {topic_label}"),
                        teach_cards: vec![],
                        practical: None,
                        exercises: vec![
                            Exercise::MultipleChoice {
                                id: format!("{id}-1.1-mc-1"),
                                prompt: p(&format!(
                                    "Which habit builds reliable skill in {topic_label} fastest?"
                                )),
                                options: vec![
                                    c("Active recall with short worked examples"),
                                    c("Passive rereading without testing yourself"),
                                    c("Guessing without checking explanations"),
                                    c("Skipping fundamentals completely"),
                                ],
                                correct: 0,
                                explanation: Some(summary.to_string()),
                            },
                            Exercise::MatchPairs {
                                id: format!("{id}-1.1-mp-1"),
                                prompt: p("Match each learning habit to why it works"),
                                left: vec![
                                    "Retrieval".to_string(),
                                    "Spacing".to_string(),
                                    "Sources".to_string(),
                                ],
                                right: vec![
                                    "Strengthens memory actively".to_string(),
                                    "Reviews just before forgetting".to_string(),
                                    "Keeps claims verifiable".to_string(),
                                ],
                                pairs: vec![(0, 0), (1, 1), (2, 2)],
                                explanation: Some(format!(
                                    "Connect every {topic_label} concept to practice and checked sources."
                                )),
                            },
                        ],
                    },
                    Lesson {
                        id: format!("{id}-1.2"),
                        title: "Mental models".to_string(),
                        objective: format!("explain how core parts of {topic_label} connect"),
                        teach_cards: vec![],
                        practical: None,
                        exercises: vec![Exercise::ReorderLines {
                            id: format!("{id}-1.2-rl-1"),
                            prompt: p("Order the worked-example practice loop"),
                            lines: vec![
                                "Solve a blank problem".to_string(),
                                "Study a worked example".to_string(),
                                "Complete a faded step".to_string(),
                            ],
                            expected: vec![1, 2, 0],
                            explanation: Some(
                                "Worked example → faded practice → independent problem."
                                    .to_string(),
                            ),
                        }],
                    },
                    Lesson {
                        id: format!("{id}-1.3"),
                        title: "Unit 1 checkpoint".to_string(),
                        objective: format!("apply {topic_label} fundamentals"),
                        teach_cards: vec![],
                        practical: None,
                        exercises: vec![Exercise::MultipleChoice {
                            id: format!("{id}-1.3-mc-1"),
                            prompt: p("What accuracy unlocks a mastery checkpoint?"),
                            options: vec![c("80% or higher"), c("20%"), c("50%"), c("10%")],
                            correct: 0,
                            explanation: Some(
                                "Mastery gating ensures solid foundations before moving up."
                                    .to_string(),
                            ),
                        }],
                    },
                ],
            },
            Unit {
                id: format!("{id}-u2"),
                title: "Applied practice".to_string(),
                title_ja: "Next steps".to_string(),
                colour: "#7C5CFF".to_string(),
                status: UnitStatus::Ready,
                summary: String::new(),
                lessons: vec![
                    Lesson {
                        id: format!("{id}-2.1"),
                        title: format!("{topic_label} in action"),
                        objective: format!("apply {topic_label} to real scenarios"),
                        teach_cards: vec![],
                        practical: None,
                        exercises: vec![Exercise::MultipleChoice {
                            id: format!("{id}-2.1-mc-1"),
                            prompt: p(&format!(
                                "When stuck on a tricky {topic_label} idea, what helps most?"
                            )),
                            options: vec![
                                c("Tap Pip for an alternative angle or visual diagram"),
                                c("Copy the answer without understanding"),
                                c("Skip checking why an error happened"),
                                c("Memorise random words out of context"),
                            ],
                            correct: 0,
                            explanation: Some(
                                "Alternative mental models and diagrams unlock real understanding."
                                    .to_string(),
                            ),
                        }],
                    },
                    Lesson {
                        id: format!("{id}-2.2"),
                        title: "Debugging & pitfalls".to_string(),
                        objective: format!("analyse common mistakes in {topic_label}"),
                        teach_cards: vec![],
                        practical: None,
                        exercises: vec![Exercise::MultipleChoice {
                            id: format!("{id}-2.2-mc-1"),
                            prompt: p("When an answer is wrong, what should you inspect first?"),
                            options: vec![
                                c("The reason and source explanation on the feedback sheet"),
                                c("Close the app immediately"),
                                c("Disable review scheduling"),
                                c("Ignore the mistake"),
                            ],
                            correct: 0,
                            explanation: Some(
                                "Understanding why turns mistakes into lasting recall.".to_string(),
                            ),
                        }],
                    },
                    Lesson {
                        id: format!("{id}-2.3"),
                        title: "Unit 2 review".to_string(),
                        objective: format!("synthesise {topic_label} fundamentals"),
                        teach_cards: vec![],
                        practical: None,
                        exercises: vec![Exercise::TypeAnswer {
                            id: format!("{id}-2.3-ta-1"),
                            prompt: p(
                                "Which spaced-repetition algorithm schedules your reviews? (4 letters)",
                            ),
                            accept: vec!["fsrs".to_string()],
                            explanation: Some(
                                "FSRS schedules cards at 90% target retention.".to_string(),
                            ),
                        }],
                    },
                ],
            },
        ],
    }
}

/// Populate Stage 1 `teach_cards` (theory + worked examples + timestamped video clips)
/// and Stage 3 `practical` hands-on tasks so NO learner ever gets dropped straight into
/// quiz questions without being taught first.
fn enrich_course_with_teaching(mut c: Course) -> Course {
    let lower = format!("{} {}", c.id.to_lowercase(), c.title.to_lowercase());
    let is_jp = is_japanese_course(&c.id, &c.title);
    let is_cpp = lower.contains("c++") || lower.contains("cpp");
    let is_rust = lower.contains("rust");
    let is_py = lower.contains("python");
    let is_cyber = lower.contains("wireshark")
        || lower.contains("nmap")
        || lower.contains("cyber")
        || lower.contains("network")
        || lower.contains("active directory")
        || lower.contains("security");
    let is_sci = lower.contains("physics")
        || lower.contains("math")
        || lower.contains("calculus")
        || lower.contains("algebra")
        || lower.contains("science");

    for unit in &mut c.units {
        for lesson in &mut unit.lessons {
            if !lesson.teach_cards.is_empty() {
                continue;
            }
            if is_jp {
                match lesson.id.as_str() {
                    "1.1" => {
                        lesson.teach_cards = vec![TeachCard {
                    evidence:None,
                    diagram_json: None,
                            title: "Japanese greetings by time of day".into(),
                            explanation: "Greetings change depending on when you meet someone. Learn the spoken pronunciation (romaji) alongside the kana before trying the quiz.".into(),
                            example_code_or_phrase: Some("おはよう (ohayou) — morning\nこんにちは (konnichiwa) — daytime\nこんばんは (konbanwa) — evening".into()),
                            key_points: vec![
                                "おはよう (ohayou) = good morning".into(),
                                "こんにちは (konnichiwa) = hello (daytime)".into(),
                                "こんばんは (konbanwa) = good evening".into(),
                            ],
                            video: Some(VideoSnippet {
                                id: "vid-jp-1".into(),
                                course_id: c.id.clone(),
                                lesson_id: lesson.id.clone(),
                                title: "Essential Japanese Greetings (Clip)".into(),
                                creator: "JapanesePod101".into(),
                                video_id: "8vR6d0eV3-0".into(),
                                full_duration_label: "12:30".into(),
                                start_secs: 20,
                                end_secs: 155,
                                why_relevant: "Hear natural pronunciation and pitch across morning, daytime, and evening greetings.".into(),
                                notes: vec![
                                    "Notice how konnichiwa uses は (wa) at the end".into(),
                                    "Repeat each greeting aloud twice before answering questions".into(),
                                ],
                            }),
                        }];
                        lesson.practical = Some(PracticalTask {
                    expected_stdout: None,
                            title: "Write a polite greeting message".into(),
                            instructions: "Compose a short daytime greeting using romaji or kana (include konnichiwa or こんにちは).".into(),
                            filename: "greeting.md".into(),
                            starter_code: "# My first Japanese greeting\n".into(),
                            required_tokens: vec!["konnichiwa".into(), "こんにちは".into()],
                            success_hint: "Nice! You can greet someone naturally in daytime Japanese.".into(),
                        });
                    }
                    _ => {
                        lesson.teach_cards = vec![TeachCard {
                    evidence:None,
                    diagram_json: None,
                            title: format!("Key phrases — {}", lesson.title),
                            explanation: format!("Review the goal before practicing: {}. Say each phrase aloud with its romaji reading.", lesson.objective),
                            example_code_or_phrase: Some("ありがとう (arigatou) — thank you\nすみません (sumimasen) — excuse me\nはい / いいえ (hai / iie) — yes / no".into()),
                            key_points: vec![
                                "Pair the spoken beat (romaji) with the written characters.".into(),
                                "Polite endings like -masu / -desu soften everyday phrases.".into(),
                            ],
                            video: None,
                        }];
                    }
                }
            } else if is_cpp {
                let is_first = lesson.id.ends_with("-1.1");
                if is_first {
                    lesson.teach_cards = vec![
                        TeachCard {
                            evidence:None,
                            diagram_json: None,
                            title: "Why std::vector & std::string beat raw arrays".into(),
                            explanation: "Modern C++ uses standard RAII containers that manage their own heap memory, track their length, and clean up automatically when leaving scope — avoiding leaks and buffer guesswork.".into(),
                            example_code_or_phrase: Some("#include <iostream>\n#include <vector>\n\nint main() {\n    std::vector<int> scores = {10, 20, 30};\n    std::cout << scores.size() << '\\n';\n}".into()),
                            key_points: vec![
                                "std::vector<T> stores a dynamically sized contiguous array.".into(),
                                "std::string safely owns text without fixed char buffers.".into(),
                                "Pass large objects as const T& to read without copying.".into(),
                            ],
                            video: Some(VideoSnippet {
                                id: "vid-cpp-1".into(),
                                course_id: c.id.clone(),
                                lesson_id: lesson.id.clone(),
                                title: "Modern C++ std::vector Explained (Clip)".into(),
                                creator: "The Cherno".into(),
                                video_id: "PocJ5jXv8No".into(),
                                full_duration_label: "16:20".into(),
                                start_secs: 60,
                                end_secs: 240,
                                why_relevant: "Visual walkthrough of contiguous heap memory and automatic resizing in std::vector.".into(),
                                notes: vec![
                                    "Elements live side-by-side in memory for fast CPU cache access".into(),
                                    "Use .push_back() and .size() instead of tracking raw lengths manually".into(),
                                ],
                            }),
                        },
                    ];
                    lesson.practical = Some(PracticalTask {
                    expected_stdout: None,
                        title: "Create & print a std::vector".into(),
                        instructions: "Edit main.cpp so it defines a `std::vector<int>`, prints its `.size()` using `std::cout`, and avoids `using namespace std;`.".into(),
                        filename: "main.cpp".into(),
                        starter_code: "#include <iostream>\n#include <vector>\n\nint main() {\n    // TODO: create a std::vector<int> and print its .size()\n    return 0;\n}\n".into(),
                        required_tokens: vec!["std::vector".into(), "std::cout".into(), ".size()".into()],
                        success_hint: "Clean modern C++! Valid vector container and explicit std:: qualification.".into(),
                    });
                } else {
                    lesson.teach_cards = vec![TeachCard {
                    evidence:None,
                    diagram_json: None,
                        title: format!("Theory — {}", lesson.title),
                        explanation: format!("Before testing your recall: {}. Keep ownership clear with RAII and enable -Wall -Wextra.", lesson.objective),
                        example_code_or_phrase: Some("auto ptr = std::make_unique<int>(42);\nvoid inspect(const std::string& s);".into()),
                        key_points: vec![
                            "Qualify std:: explicitly in headers instead of using namespace std;".into(),
                            "Prefer std::make_unique over raw new/delete.".into(),
                        ],
                        video: None,
                    }];
                }
            } else if is_rust {
                let is_first = lesson.id.ends_with("-1.1");
                lesson.teach_cards = vec![TeachCard {
                    evidence:None,
                    diagram_json: None,
                    title: format!("Theory — {}", lesson.title),
                    explanation: "Every heap value in Rust has one owner at a time. Borrow read-only access with `&T` or exclusive write access with `&mut T`, and handle errors with `?` instead of `.unwrap()`.".into(),
                    example_code_or_phrase: Some("fn length(s: &str) -> usize {\n    s.len()\n}".into()),
                    key_points: vec![
                        "One owner frees memory automatically at scope exit.".into(),
                        "Many &T borrows OR one &mut T borrow at a time.".into(),
                        "Use ? on Result/Option to propagate errors cleanly.".into(),
                    ],
                    video: is_first.then(|| VideoSnippet {
                        id: "vid-rs-1".into(),
                        course_id: c.id.clone(),
                        lesson_id: lesson.id.clone(),
                        title: "Rust Ownership in 3 Minutes (Clip)".into(),
                        creator: "Let's Get Rusty".into(),
                        video_id: "VFIOSWy93H0".into(),
                        full_duration_label: "14:10".into(),
                        start_secs: 45,
                        end_secs: 210,
                        why_relevant: "Clear mental model of moves, borrows, and automatic Drop cleanup.".into(),
                        notes: vec!["Moving transfers ownership; borrowing keeps the original owner valid".into()],
                    }),
                }];
                if is_first {
                    lesson.practical = Some(PracticalTask {
                    expected_stdout: None,
                        title: "Borrow a String instead of moving it".into(),
                        instructions: "Write a small Rust function taking `&str` and call `println!` without `.unwrap()`.".into(),
                        filename: "main.rs".into(),
                        starter_code: "fn main() {\n    let msg = String::from(\"hello lore\");\n    // TODO: borrow msg with &msg and print its length\n}\n".into(),
                        required_tokens: vec!["&".into(), "println!".into()],
                        success_hint: "Zero moves, zero panics — idiomatic Rust borrowing!".into(),
                    });
                }
            } else if is_py {
                let is_first = lesson.id.ends_with("-1.1");
                lesson.teach_cards = vec![TeachCard {
                    evidence:None,
                    diagram_json: None,
                    title: format!("Theory — {}", lesson.title),
                    explanation: "Python functions use `def` and clear type hints (`->`). Dictionaries store key → value pairs for instant lookup, and tests verify behavior with `assert`.".into(),
                    example_code_or_phrase: Some("def greet(name: str) -> str:\n    return f\"Hello, {name}!\"".into()),
                    key_points: vec![
                        "Use type hints on function arguments and return types.".into(),
                        "Catch specific exceptions (e.g. ValueError), never bare except:.".into(),
                    ],
                    video: None,
                }];
                if is_first {
                    lesson.practical = Some(PracticalTask {
                    expected_stdout: None,
                        title: "Write a typed helper & assert".into(),
                        instructions: "Define a function with `def` and type hints, then verify it with `assert`.".into(),
                        filename: "script.py".into(),
                        starter_code: "# Define add(a: int, b: int) -> int and test with assert\n".into(),
                        required_tokens: vec!["def ".into(), "assert".into()],
                        success_hint: "Clean typed Python with automated assertion!".into(),
                    });
                }
            } else if is_cyber {
                let is_first = lesson.id.ends_with("-1.1");
                lesson.teach_cards = vec![TeachCard {
                    evidence:None,
                    diagram_json: None,
                    title: format!("Theory — {}", lesson.title),
                    explanation: "Packet captures inspect network conversations layer by layer. Display filters narrow visible frames without deleting the underlying pcap data.".into(),
                    example_code_or_phrase: Some("tshark -r sample-http.pcap -Y \"tcp.port == 80\"".into()),
                    key_points: vec![
                        "TCP starts with a 3-way handshake: SYN → SYN-ACK → ACK.".into(),
                        "Display filter tcp.port == 80 shows both source and destination HTTP traffic.".into(),
                    ],
                    video: None,
                }];
                if is_first {
                    lesson.practical = Some(PracticalTask {
                    expected_stdout: None,
                        title: "Filter HTTP traffic in Wireshark syntax".into(),
                        instructions: "Write a display filter targeting TCP port 80 inside `filter.txt` (authorized local capture only).".into(),
                        filename: "filter.txt".into(),
                        starter_code: "# Enter Wireshark display filter below:\n".into(),
                        required_tokens: vec!["tcp.port".into(), "80".into()],
                        success_hint: "Spot-on display filter targeting TCP port 80!".into(),
                    });
                }
            } else if is_sci {
                let is_first = lesson.id.ends_with("-1.1");
                lesson.teach_cards = vec![TeachCard {
                    evidence:None,
                    diagram_json: None,
                    title: format!("Theory — {}", lesson.title),
                    explanation: "Only unbalanced forces change an object's velocity. Subtract opposing friction from the applied push to find the net force vector (F_net = F − f).".into(),
                    example_code_or_phrase: Some("F_push = 12 N (right)\nf_friction = 6 N (left)\nF_net = 12 − 6 = +6 N (accelerates right)".into()),
                    key_points: vec![
                        "Normal force N and gravity mg cancel on a flat surface.".into(),
                        "Tap Pip anytime for an interactive animated vector or parabola graph!".into(),
                    ],
                    video: None,
                }];
                if is_first {
                    lesson.practical = Some(PracticalTask {
                        expected_stdout: None,
                        title: "Work out net force step by step".into(),
                        instructions:
                            "Write a one-line calculation showing `F_net = 12 - 6 = 6 N`.".into(),
                        filename: "forces.md".into(),
                        starter_code: "F_net = ".into(),
                        required_tokens: vec!["6".into()],
                        success_hint: "Correct! Unbalanced +6 N right accelerates the object."
                            .into(),
                    });
                }
            } else {
                lesson.teach_cards = vec![TeachCard {
                    evidence: None,
                    diagram_json: None,
                    title: format!("Concept — {}", lesson.title),
                    explanation: format!(
                        "Start with the core idea before answering questions: {}. Connect it to one real example you can picture.",
                        lesson.objective
                    ),
                    example_code_or_phrase: None,
                    key_points: vec![
                        "Read the rule carefully, then test yourself without peeking.".into(),
                        "Tap Pip anytime for an alternative angle or visual diagram.".into(),
                    ],
                    video: None,
                }];
            }
        }
    }
    c
}

/// Generate course-matched starter FSRS flashcards so non-Japanese learners
/// never receive hardcoded Japanese flashcards.
pub fn starter_cards_for_course(c: &Course, now_ts: i64) -> Vec<SrsCard> {
    if is_japanese_course(&c.id, &c.title) {
        return crate::study::generate_flashcards(now_ts)
            .into_iter()
            .map(|(card, _)| card)
            .collect();
    }
    let mut cards = Vec::new();
    for unit in &c.units {
        for lesson in &unit.lessons {
            for (i, ex) in lesson.exercises.iter().enumerate() {
                let (front, back, hint) = match ex {
                    Exercise::MultipleChoice {
                        prompt,
                        options,
                        correct,
                        explanation,
                        ..
                    } => {
                        let ans = options
                            .get(*correct)
                            .map(|o| o.text.clone())
                            .unwrap_or_default();
                        (prompt.text.clone(), ans, explanation.clone())
                    }
                    Exercise::TypeAnswer {
                        prompt,
                        accept,
                        explanation,
                        ..
                    } => (
                        prompt.text.clone(),
                        accept.first().cloned().unwrap_or_default(),
                        explanation.clone(),
                    ),
                    Exercise::FillBlank {
                        before,
                        after,
                        accept,
                        explanation,
                        ..
                    } => (
                        format!("{before}_____{after}"),
                        accept.first().cloned().unwrap_or_default(),
                        explanation.clone(),
                    ),
                    _ => continue,
                };
                cards.push(SrsCard {
                    card_id: format!("starter-{}-{}-{i}", c.id, lesson.id),
                    front,
                    back,
                    hint,
                    pronunciation: None,
                    unit_id: unit.id.clone(),
                    source_id: format!("lesson:{}", lesson.id),
                    memory: None,
                    scheduled_days: 0,
                    due_ts: now_ts,
                    last_review_ts: None,
                    reps: 0,
                    lapses: 0,
                });
                if cards.len() >= 6 {
                    return cards;
                }
            }
        }
    }
    cards
}

/// Sanity: the two units carry the plan's rotating colours.
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Every lesson has at least one exercise, and every unit has at least one
    /// lesson (plan §7 task 2 accept: "every lesson has ≥1 exercise").
    #[test]
    fn every_lesson_has_exercises() {
        let course = course();
        assert!(!course.units.is_empty(), "course has units");
        for unit in &course.units {
            assert!(!unit.lessons.is_empty(), "unit {} has lessons", unit.id);
            for lesson in &unit.lessons {
                assert!(
                    !lesson.exercises.is_empty(),
                    "lesson {} has ≥1 exercise",
                    lesson.id
                );
            }
        }
    }

    /// Every exercise id is unique across the whole course (plan §7 task 2
    /// accept: "every exercise id is unique").
    #[test]
    fn exercise_ids_are_unique() {
        let course = course();
        let mut seen = HashSet::new();
        for unit in &course.units {
            for lesson in &unit.lessons {
                for ex in &lesson.exercises {
                    let id = match ex {
                        Exercise::MultipleChoice { id, .. }
                        | Exercise::TapToBuild { id, .. }
                        | Exercise::MatchPairs { id, .. }
                        | Exercise::FillBlank { id, .. }
                        | Exercise::TypeAnswer { id, .. }
                        | Exercise::ReorderLines { id, .. } => id,
                    };
                    assert!(seen.insert(id.clone()), "duplicate exercise id: {id}");
                }
            }
        }
    }

    /// Lesson + unit ids are unique too (the Path entry keys off them).
    #[test]
    fn lesson_and_unit_ids_are_unique() {
        let course = course();
        let mut lessons = HashSet::new();
        let mut units = HashSet::new();
        for unit in &course.units {
            assert!(units.insert(unit.id.clone()), "duplicate unit id");
            for lesson in &unit.lessons {
                assert!(lessons.insert(lesson.id.clone()), "duplicate lesson id");
            }
        }
    }

    /// The course exercises all 6 exercise types between them (plan §4).
    #[test]
    fn course_covers_all_six_types() {
        let course = course();
        let mut types = HashSet::new();
        for unit in &course.units {
            for lesson in &unit.lessons {
                for ex in &lesson.exercises {
                    let tag = match ex {
                        Exercise::MultipleChoice { .. } => "multiple-choice",
                        Exercise::TapToBuild { .. } => "tap-to-build",
                        Exercise::MatchPairs { .. } => "match-pairs",
                        Exercise::FillBlank { .. } => "fill-blank",
                        Exercise::TypeAnswer { .. } => "type-answer",
                        Exercise::ReorderLines { .. } => "reorder-lines",
                    };
                    types.insert(tag);
                }
            }
        }
        for expected in [
            "multiple-choice",
            "tap-to-build",
            "match-pairs",
            "fill-blank",
            "type-answer",
            "reorder-lines",
        ] {
            assert!(types.contains(expected), "course covers {expected}");
        }
    }

    /// The course serialises to JSON and back (the shape the later generation
    /// pipeline + API will use).
    #[test]
    fn course_round_trips_through_json() {
        let course = course();
        let json = serde_json::to_string(&course).expect("serialise course");
        let back: Course = serde_json::from_str(&json).expect("deserialise course");
        assert_eq!(course, back);
    }

    /// Sanity: the two units carry the plan's rotating colours.
    #[test]
    fn units_have_plan_colours() {
        let course = course();
        assert_eq!(course.units[0].colour, "#FFB020");
        assert_eq!(course.units[1].colour, "#14B8A6");
    }

    #[test]
    fn every_japanese_choice_and_unit_title_has_romaji() {
        let c = course();
        for unit in &c.units {
            assert!(
                japanese_romaji(&unit.title_ja).is_some(),
                "missing romaji for unit title {}",
                unit.title_ja
            );
            for lesson in &unit.lessons {
                for ex in &lesson.exercises {
                    match ex {
                        Exercise::MultipleChoice { options, .. } => {
                            for opt in options {
                                assert!(
                                    japanese_romaji(&opt.text).is_some(),
                                    "missing romaji for MC choice {}",
                                    opt.text
                                );
                            }
                        }
                        Exercise::TapToBuild { tiles, .. } => {
                            for t in tiles {
                                assert!(
                                    japanese_romaji(t).is_some(),
                                    "missing romaji for tile {t}"
                                );
                            }
                        }
                        Exercise::MatchPairs { left, .. } => {
                            for l in left {
                                assert!(
                                    japanese_romaji(l).is_some(),
                                    "missing romaji for pair {l}"
                                );
                            }
                        }
                        Exercise::ReorderLines { lines, .. } => {
                            for ln in lines {
                                assert!(
                                    japanese_romaji(ln).is_some(),
                                    "missing romaji for line {ln}"
                                );
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    #[test]
    fn build_custom_course_creates_valid_two_unit_course() {
        let c = build_custom_course(
            "c-core-fundamentals",
            "C++ — Core fundamentals",
            "Hands-on C++ foundations",
            "Beginner",
        );
        assert_eq!(c.id, "c-core-fundamentals");
        assert_eq!(c.units.len(), 2);
        let mut lesson_ids = HashSet::new();
        for u in &c.units {
            assert_eq!(u.lessons.len(), 3);
            for l in &u.lessons {
                assert!(!l.exercises.is_empty());
                assert!(lesson_ids.insert(l.id.clone()));
            }
        }
        let (glyph, code, _) = course_badge(&c.id, &c.title);
        assert_eq!(glyph, "C+");
        assert_eq!(code, "C++");

        let dump = serde_json::to_string(&c).expect("serialize cpp course");
        assert!(dump.contains("std::vector"));
        assert!(dump.contains("std::make_unique"));
        assert!(dump.contains("raii"));
        assert!(!dump.contains("Type 'ready'"));
        assert!(!is_japanese_course(&c.id, &c.title));
        assert!(is_japanese_course("jp-basics", "Japanese basics"));

        // Stage 1 teach_cards & Stage 3 practical task exist on Lesson 1.1 of C++ & Japanese
        assert!(!c.units[0].lessons[0].teach_cards.is_empty());
        assert!(c.units[0].lessons[0].teach_cards[0].video.is_some());
        assert!(c.units[0].lessons[0].practical.is_some());
        let jp = course();
        assert!(!jp.units[0].lessons[0].teach_cards.is_empty());
        assert!(jp.units[0].lessons[0].practical.is_some());

        let starter = starter_cards_for_course(&c, 1_700_000_000);
        assert!(!starter.is_empty());
        assert!(
            starter
                .iter()
                .all(|card| !card.front.contains("こんにちは"))
        );
    }
}
