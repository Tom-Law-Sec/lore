//! Language lessons show one thing per screen, with nothing to scroll.
use crate::course::{Course, TeachCard, is_japanese_course};

/// Longest block of explanation that fits a phone screen beside its heading.
const PAGE_CHARS: usize = 220;

pub fn is_language_course(course: &Course) -> bool {
    let names = "language japanese hiragana spanish french german italian korean chinese mandarin cantonese russian arabic portuguese hindi dutch greek turkish polish swedish thai vietnamese hebrew english";
    let text = format!("{} {}", course.topic, course.title).to_lowercase();
    is_japanese_course(&course.id, &course.title)
        || (!text.contains("programming")
            && text
                .split(|c: char| !c.is_alphabetic())
                .any(|w| w != "language" && names.split(' ').any(|n| n == w)))
}

fn chunks(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for sentence in text.split_inclusive(['.', '!', '?', '。', '！', '？', '\n']) {
        match out.last_mut() {
            Some(last) if last.chars().count() + sentence.chars().count() <= PAGE_CHARS => {
                last.push_str(sentence)
            }
            _ => out.push(sentence.to_string()),
        }
    }
    out.iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// One entry per phrase line. A plain reading or meaning on its own line stays
/// with the phrase above it.
fn phrases(example: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in example.lines().map(str::trim).filter(|l| !l.is_empty()) {
        match out.last_mut() {
            Some(last) if line.is_ascii() && !last.is_ascii() => {
                let join = if line.starts_with('(') { " " } else { " — " };
                last.push_str(join);
                last.push_str(line);
            }
            _ => out.push(line.to_string()),
        }
    }
    out
}

/// Split each card into pages: the explanation in short pieces, each phrase, the
/// takeaways, then any diagram or clip. Each page keeps its card's index.
pub fn pages(cards: &[TeachCard]) -> Vec<(usize, TeachCard)> {
    let mut out = Vec::new();
    for (i, card) in cards.iter().enumerate() {
        let empty = TeachCard {
            evidence: None,
            diagram_json: None,
            title: card.title.clone(),
            explanation: String::new(),
            example_code_or_phrase: None,
            key_points: vec![],
            video: None,
        };
        let mut add = |page: TeachCard| out.push((i, page));
        for explanation in chunks(&card.explanation) {
            add(TeachCard {
                explanation,
                ..empty.clone()
            });
        }
        for phrase in card.example_code_or_phrase.iter().flat_map(|e| phrases(e)) {
            add(TeachCard {
                example_code_or_phrase: Some(phrase),
                ..empty.clone()
            });
        }
        if !card.key_points.is_empty() {
            add(TeachCard {
                key_points: card.key_points.clone(),
                ..empty.clone()
            });
        }
        if card.diagram_json.is_some() {
            add(TeachCard {
                diagram_json: card.diagram_json.clone(),
                ..empty.clone()
            });
        }
        if card.video.is_some() {
            add(TeachCard {
                video: card.video.clone(),
                ..empty.clone()
            });
        }
    }
    out
}

#[test]
fn pages_are_short_and_keep_every_word() {
    let text = "A short sentence about greetings. ".repeat(20);
    let card = TeachCard {
        evidence: None,
        diagram_json: None,
        title: "Hello".into(),
        explanation: text.clone(),
        example_code_or_phrase: Some("こんにちは\n\nこんばんは".into()),
        key_points: vec!["Say it in the day".into()],
        video: None,
    };
    let pages = pages(&[card]);
    assert!(pages.len() > 3);
    let phrases: Vec<_> = pages
        .iter()
        .filter_map(|(_, p)| p.example_code_or_phrase.as_deref())
        .collect();
    assert_eq!(phrases, ["こんにちは", "こんばんは"]);
    let joined: Vec<_> = pages
        .iter()
        .flat_map(|(_, p)| p.explanation.split_whitespace())
        .collect();
    assert_eq!(joined, text.split_whitespace().collect::<Vec<_>>());
    assert!(
        pages
            .iter()
            .all(|(_, p)| p.explanation.chars().count() <= PAGE_CHARS)
    );
}

#[test]
fn a_reading_stays_with_its_phrase() {
    assert_eq!(
        phrases("行きます\n(ikimasu)\nI go\n\n参ります"),
        ["行きます (ikimasu) — I go", "参ります"]
    );
    assert_eq!(phrases("Bonjour\nSalut"), ["Bonjour", "Salut"]);
}

#[test]
fn only_languages_are_paged() {
    let mut course = crate::course();
    assert!(is_language_course(&course));
    for (topic, expected) in [
        ("French for travel", true),
        ("JLPT N2 Japanese", true),
        ("Rust Programming Language", false),
        ("British Empire", false),
    ] {
        course.id = "x".into();
        course.topic = topic.into();
        course.title = topic.into();
        assert_eq!(is_language_course(&course), expected, "{topic}");
    }
}
