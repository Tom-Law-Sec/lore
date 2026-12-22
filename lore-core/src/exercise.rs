//! Exercise model (LORE-BUILD.md §8, Phase 2 plan §3).
//!
//! Each of the 6 Phase 2 exercise types is a [`Exercise`] enum variant with a
//! self-contained serde JSON payload and a pure grader ([`grade`]). An exercise
//! is correct or wrong — no partial credit in Phase 2 (adaptive difficulty /
//! partial credit is Phase 3/4).
//!
//! Text grading (fill-the-blank, type-answer) normalises both sides
//! (trim → collapse whitespace → casefold) and compares against an explicit
//! `accept` list — for Japanese that list carries the romaji + kana variants.
//! No fuzzy matching, no library, no guessing.

use serde::{Deserialize, Serialize};

/// The stimulus shown above the answer area (the phrase to produce or the
/// question to answer).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    /// Main stimulus text, e.g. `"Nice to meet you"` or
    /// `"How do you say 'thank you'?"`.
    pub text: String,
    /// Optional secondary line / context hint, e.g. `"after saying your name"`.
    pub sub: Option<String>,
    /// Optional phonetic pronunciation in the learner's script (NOT the translation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pronunciation: Option<String>,
}

/// One option in a [`Exercise::MultipleChoice`].
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub text: String,
    /// Optional phonetic pronunciation in the learner's script (e.g. romaji,
    /// pinyin, Arabic/Cyrillic transliteration, or phonetic English for
    /// non-English native speakers). Never the translated meaning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pronunciation: Option<String>,
}

impl Choice {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            pronunciation: None,
        }
    }

    pub fn with_pronunciation(text: impl Into<String>, pronunciation: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            pronunciation: Some(pronunciation.into()),
        }
    }
}

/// The 6 Phase 2 exercise types. Each variant is a self-contained JSON payload;
/// `id` is unique across the whole course. Serialised internally-tagged on
/// `"type"` with kebab-case variant names (`"multiple-choice"`, `"tap-to-build"`,
/// …) so the same shape can later be produced by the generation pipeline.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Exercise {
    /// Pick the correct option from a list.
    MultipleChoice {
        id: String,
        prompt: Prompt,
        options: Vec<Choice>,
        /// Index into `options` of the correct answer.
        correct: usize,
        explanation: Option<String>,
    },
    /// Tap word tiles in order to build the target phrase. The widget shuffles
    /// `tiles` for display (deterministically — see the Phase 2 plan); `expected`
    /// indexes into the *original* `tiles` order.
    TapToBuild {
        id: String,
        prompt: Prompt,
        tiles: Vec<String>,
        /// The correct ordered sequence of tile indices.
        expected: Vec<usize>,
        explanation: Option<String>,
    },
    /// Match items across two columns (e.g. JP ↔ EN). The widget shuffles each
    /// column for display (deterministically); `pairs` indexes into the
    /// *original* `left` / `right` orders.
    MatchPairs {
        id: String,
        prompt: Prompt,
        left: Vec<String>,
        right: Vec<String>,
        /// Correct `(left_index, right_index)` pairings.
        pairs: Vec<(usize, usize)>,
        explanation: Option<String>,
    },
    /// Type the missing word(s) in a sentence. `before` / `after` bracket the
    /// blank explicitly (unambiguous — no `blank_index`; Gemini review tweak).
    FillBlank {
        id: String,
        prompt: Prompt,
        /// Text before the blank.
        before: String,
        /// Text after the blank.
        after: String,
        /// Accepted answers (normalised comparison; romaji + kana variants).
        accept: Vec<String>,
        explanation: Option<String>,
    },
    /// Free-text answer to a prompt.
    TypeAnswer {
        id: String,
        prompt: Prompt,
        /// Accepted answers (normalised comparison).
        accept: Vec<String>,
        explanation: Option<String>,
    },
    /// Reorder shuffled sentence lines/tokens (Parsons) into the target. The
    /// widget shuffles `lines` for display (deterministically); `expected`
    /// indexes into the *original* `lines` order.
    ReorderLines {
        id: String,
        prompt: Prompt,
        lines: Vec<String>,
        /// The correct ordered sequence of line indices.
        expected: Vec<usize>,
        explanation: Option<String>,
    },
}

/// The learner's answer to an exercise. The variant matches the exercise type;
/// a mismatched variant grades as wrong (defensive — widgets only emit the
/// matching variant).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Multiple choice: the selected option index.
    Choice(usize),
    /// Tap-to-build / reorder: an ordered list of tile/line indices.
    Sequence(Vec<usize>),
    /// Match pairs: `(left_index, right_index)` pairs.
    Pairs(Vec<(usize, usize)>),
    /// Fill-blank / type-answer: free text.
    Text(String),
}

/// Normalise free text for comparison: trim, collapse whitespace runs, casefold,
/// and fold what a phone or Japanese keyboard types differently (curly quotes,
/// full-width ASCII, a closing full stop). Japanese is compared against the
/// explicit `accept` list (no fuzzy matching). Exposed for tests + the later
/// API/persistence layers.
pub fn normalise(text: &str) -> String {
    let folded: String = text
        .chars()
        .map(|c| match c {
            '‘' | '’' | 'ʼ' => '\'',
            '“' | '”' => '"',
            // Full-width forms sit at a fixed distance from ASCII.
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            c => c,
        })
        .collect();
    let joined = folded
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    match joined.trim_end_matches(['.', '。']).trim_end() {
        "" => joined, // the answer is the full stop itself
        bare => bare.to_string(),
    }
}

/// Grade an answer against an exercise. Pure: no side effects. An exercise is
/// correct or wrong (no partial credit in Phase 2).
pub fn grade(exercise: &Exercise, answer: &Answer) -> bool {
    match exercise {
        Exercise::MultipleChoice { correct, .. } => {
            matches!(answer, Answer::Choice(sel) if *sel == *correct)
        }
        Exercise::TapToBuild {
            tiles, expected, ..
        } => {
            matches!(answer, Answer::Sequence(seq) if same_order(tiles, seq, expected))
        }
        Exercise::MatchPairs {
            left, right, pairs, ..
        } => match answer {
            Answer::Pairs(user) => pairs_equivalent(left, right, user, pairs),
            _ => false,
        },
        Exercise::FillBlank { accept, .. } => text_matches(answer, accept),
        Exercise::TypeAnswer { accept, .. } => text_matches(answer, accept),
        Exercise::ReorderLines {
            lines, expected, ..
        } => {
            matches!(answer, Answer::Sequence(seq) if same_order(lines, seq, expected))
        }
    }
}

/// Two tiles with the same text look identical, so either one is right.
fn same_order(items: &[String], user: &[usize], correct: &[usize]) -> bool {
    let text = |i: &usize| items.get(*i);
    user.len() == correct.len()
        && user
            .iter()
            .zip(correct)
            .all(|(u, c)| u == c || (text(u).is_some() && text(u) == text(c)))
}

/// True if the user's pairs are equivalent to the correct pairs. The order the
/// user forms the pairs in does not matter (they may tap across columns in any
/// order), so both sides are sorted before comparing. Labels are compared rather
/// than positions, because two identical labels cannot be told apart.
fn pairs_equivalent(
    left: &[String],
    right: &[String],
    user: &[(usize, usize)],
    correct: &[(usize, usize)],
) -> bool {
    let labels = |pairs: &[(usize, usize)]| {
        let mut out: Vec<_> = pairs
            .iter()
            .map(|(l, r)| (left.get(*l), right.get(*r)))
            .collect();
        out.sort_unstable();
        out
    };
    labels(user) == labels(correct)
}

/// True if the answer is text that normalises to one of the accepted answers.
fn text_matches(answer: &Answer, accept: &[String]) -> bool {
    match answer {
        Answer::Text(text) => {
            let norm = normalise(text);
            accept.iter().any(|a| normalise(a) == norm)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prompt(text: &str) -> Prompt {
        Prompt {
            text: text.to_string(),
            sub: None,
            pronunciation: None,
        }
    }

    // ---- normalise -------------------------------------------------------

    #[test]
    fn normalise_trims_collapses_and_casefolds() {
        assert_eq!(normalise("  Hello   WORLD  "), "hello world");
        assert_eq!(normalise("Hello"), "hello");
        assert_eq!(normalise(""), "");
        assert_eq!(normalise("   "), "");
        // Tabs / newlines collapse too.
        assert_eq!(normalise("a\tb\nc"), "a b c");
    }

    #[test]
    fn normalise_folds_keyboard_variants_but_keeps_code_marks() {
        assert_eq!(normalise("don’t"), normalise("don't"));
        assert_eq!(normalise("２０"), "20");
        assert_eq!(normalise("ありがとう。"), "ありがとう");
        assert_eq!(normalise("."), ".");
        assert_ne!(normalise("println!"), normalise("println"));
    }

    #[test]
    fn identical_labels_are_interchangeable() {
        let text = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let pairs = Exercise::MatchPairs {
            id: "m".into(),
            prompt: prompt("State at room temperature"),
            left: text(&["oxygen", "iron", "helium"]),
            right: text(&["gas", "solid", "gas"]),
            pairs: vec![(0, 0), (1, 1), (2, 2)],
            explanation: None,
        };
        assert!(grade(&pairs, &Answer::Pairs(vec![(0, 2), (1, 1), (2, 0)])));
        assert!(!grade(&pairs, &Answer::Pairs(vec![(0, 1), (1, 0), (2, 2)])));
        let tiles = Exercise::TapToBuild {
            id: "t".into(),
            prompt: prompt("Build it"),
            tiles: text(&["the", "cat", "the", "mat"]),
            expected: vec![0, 1, 2, 3],
            explanation: None,
        };
        assert!(grade(&tiles, &Answer::Sequence(vec![2, 1, 0, 3])));
        assert!(!grade(&tiles, &Answer::Sequence(vec![1, 0, 2, 3])));
    }

    // ---- MultipleChoice --------------------------------------------------

    fn mc() -> Exercise {
        Exercise::MultipleChoice {
            id: "mc-1".into(),
            prompt: prompt("How do you say 'thank you'?"),
            options: vec![
                Choice::new("ありがとう"),
                Choice::new("すみません"),
                Choice::new("はい"),
            ],
            correct: 0,
            explanation: Some("ありがとう = thank you.".into()),
        }
    }

    #[test]
    fn multiple_choice_correct_and_wrong() {
        let ex = mc();
        assert!(grade(&ex, &Answer::Choice(0)));
        assert!(!grade(&ex, &Answer::Choice(1)));
        assert!(!grade(&ex, &Answer::Choice(2)));
    }

    #[test]
    fn multiple_choice_mismatched_answer_is_wrong() {
        let ex = mc();
        assert!(!grade(&ex, &Answer::Text("ありがとう".into())));
        assert!(!grade(&ex, &Answer::Sequence(vec![0])));
    }

    // ---- TapToBuild ------------------------------------------------------

    fn tap() -> Exercise {
        Exercise::TapToBuild {
            id: "tap-1".into(),
            prompt: prompt("Build: はじめまして"),
            tiles: vec!["まして".into(), "はじめ".into()],
            expected: vec![1, 0],
            explanation: None,
        }
    }

    #[test]
    fn tap_to_build_correct_and_wrong() {
        let ex = tap();
        assert!(grade(&ex, &Answer::Sequence(vec![1, 0])));
        assert!(!grade(&ex, &Answer::Sequence(vec![0, 1])));
        // Wrong length.
        assert!(!grade(&ex, &Answer::Sequence(vec![1])));
    }

    #[test]
    fn tap_to_build_mismatched_answer_is_wrong() {
        let ex = tap();
        assert!(!grade(&ex, &Answer::Choice(0)));
        assert!(!grade(&ex, &Answer::Text("はじめまして".into())));
    }

    // ---- MatchPairs ------------------------------------------------------

    fn match_pairs() -> Exercise {
        Exercise::MatchPairs {
            id: "match-1".into(),
            prompt: prompt("Match JP ↔ EN"),
            left: vec!["ありがとう".into(), "すみません".into(), "はい".into()],
            right: vec!["yes".into(), "thank you".into(), "sorry".into()],
            // left[0]↔right[1], left[1]↔right[2], left[2]↔right[0]
            pairs: vec![(0, 1), (1, 2), (2, 0)],
            explanation: None,
        }
    }

    #[test]
    fn match_pairs_all_correct_any_order() {
        let ex = match_pairs();
        // Same pairs, different order — still correct.
        assert!(grade(&ex, &Answer::Pairs(vec![(2, 0), (0, 1), (1, 2)])));
        assert!(grade(&ex, &Answer::Pairs(vec![(0, 1), (1, 2), (2, 0)])));
    }

    #[test]
    fn match_pairs_one_wrong_is_wrong() {
        let ex = match_pairs();
        // (0,0) is wrong (left[0]=ありがとう matches right[1], not right[0]).
        assert!(!grade(&ex, &Answer::Pairs(vec![(0, 0), (1, 2), (2, 1)])));
        // Missing a pair.
        assert!(!grade(&ex, &Answer::Pairs(vec![(0, 1), (1, 2)])));
    }

    #[test]
    fn match_pairs_mismatched_answer_is_wrong() {
        let ex = match_pairs();
        assert!(!grade(&ex, &Answer::Sequence(vec![0, 1, 2])));
        assert!(!grade(&ex, &Answer::Text("x".into())));
    }

    // ---- FillBlank -------------------------------------------------------

    fn fill_blank() -> Exercise {
        Exercise::FillBlank {
            id: "fill-1".into(),
            prompt: prompt("Complete the sentence"),
            before: "I am".into(),
            after: "years old.".into(),
            accept: vec!["20".into(), "twenty".into()],
            explanation: None,
        }
    }

    #[test]
    fn fill_blank_correct_and_wrong() {
        let ex = fill_blank();
        assert!(grade(&ex, &Answer::Text("20".into())));
        assert!(grade(&ex, &Answer::Text("twenty".into())));
        assert!(!grade(&ex, &Answer::Text("21".into())));
        assert!(!grade(&ex, &Answer::Text("".into())));
    }

    #[test]
    fn fill_blank_normalisation_edge_cases() {
        let ex = fill_blank();
        // Case + surrounding whitespace normalise away.
        assert!(grade(&ex, &Answer::Text("  TWENTY  ".into())));
        // Internal whitespace collapses.
        let ex2 = Exercise::FillBlank {
            id: "fill-2".into(),
            prompt: prompt("x"),
            before: "a".into(),
            after: "b".into(),
            accept: vec!["hello world".into()],
            explanation: None,
        };
        assert!(grade(&ex2, &Answer::Text("HELLO   WORLD".into())));
    }

    #[test]
    fn fill_blank_mismatched_answer_is_wrong() {
        let ex = fill_blank();
        assert!(!grade(&ex, &Answer::Choice(0)));
        assert!(!grade(&ex, &Answer::Sequence(vec![0])));
    }

    // ---- TypeAnswer ------------------------------------------------------

    fn type_answer() -> Exercise {
        Exercise::TypeAnswer {
            id: "type-1".into(),
            prompt: prompt("Type 'thank you' in Japanese"),
            accept: vec!["ありがとう".into(), "arigatou".into()],
            explanation: None,
        }
    }

    #[test]
    fn type_answer_correct_and_wrong() {
        let ex = type_answer();
        assert!(grade(&ex, &Answer::Text("ありがとう".into())));
        assert!(grade(&ex, &Answer::Text("Arigatou".into())));
        assert!(!grade(&ex, &Answer::Text("すみません".into())));
    }

    #[test]
    fn type_answer_mismatched_answer_is_wrong() {
        let ex = type_answer();
        assert!(!grade(&ex, &Answer::Choice(0)));
        assert!(!grade(&ex, &Answer::Pairs(vec![(0, 1)])));
    }

    // ---- ReorderLines ----------------------------------------------------

    fn reorder() -> Exercise {
        Exercise::ReorderLines {
            id: "reorder-1".into(),
            prompt: prompt("Reorder: はじめまして"),
            lines: vec!["まして".into(), "はじめ".into()],
            expected: vec![1, 0],
            explanation: None,
        }
    }

    #[test]
    fn reorder_lines_correct_and_wrong() {
        let ex = reorder();
        assert!(grade(&ex, &Answer::Sequence(vec![1, 0])));
        assert!(!grade(&ex, &Answer::Sequence(vec![0, 1])));
    }

    #[test]
    fn reorder_lines_mismatched_answer_is_wrong() {
        let ex = reorder();
        assert!(!grade(&ex, &Answer::Text("はじめまして".into())));
        assert!(!grade(&ex, &Answer::Choice(1)));
    }

    // ---- serde round-trip (payload shape) --------------------------------

    #[test]
    fn exercise_round_trips_through_json() {
        let ex = mc();
        let json = serde_json::to_string(&ex).expect("serialise");
        // Internally tagged on "type", kebab-case variant name.
        assert!(json.contains("\"type\":\"multiple-choice\""), "got {json}");
        let back: Exercise = serde_json::from_str(&json).expect("deserialise");
        assert_eq!(back, ex);
    }

    #[test]
    fn every_variant_round_trips() {
        let exercises = vec![
            mc(),
            tap(),
            match_pairs(),
            fill_blank(),
            type_answer(),
            reorder(),
        ];
        for ex in exercises {
            let json = serde_json::to_string(&ex).expect("serialise");
            let back: Exercise = serde_json::from_str(&json).expect("deserialise");
            assert_eq!(back, ex, "round-trip failed for {json}");
        }
    }

    #[test]
    fn answer_round_trips_through_json() {
        for answer in [
            Answer::Choice(2),
            Answer::Sequence(vec![1, 0]),
            Answer::Pairs(vec![(0, 1), (1, 0)]),
            Answer::Text("hello".into()),
        ] {
            let json = serde_json::to_string(&answer).expect("serialise");
            let back: Answer = serde_json::from_str(&json).expect("deserialise");
            assert_eq!(back, answer, "round-trip failed for {json}");
        }
    }
}
