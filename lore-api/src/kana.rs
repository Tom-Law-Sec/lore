//! Short, hand-checked steps before the generated Japanese syllabus.
use lore_core::{Choice, Course, Evidence, Exercise, Lesson, Prompt, TeachCard, Unit, UnitStatus};

const ROWS: [[(char, &str); 5]; 2] = [
    [
        ('あ', "a"),
        ('い', "i"),
        ('う', "u"),
        ('え', "e"),
        ('お', "o"),
    ],
    [
        ('か', "ka"),
        ('き', "ki"),
        ('く', "ku"),
        ('け', "ke"),
        ('こ', "ko"),
    ],
];

pub fn applies(topic: &str, level: &str) -> bool {
    let topic = topic.to_lowercase();
    (level.trim().is_empty() || level.to_lowercase().contains("beginner"))
        && (topic.contains("japanese")
            || topic.contains("hiragana")
            || topic.contains("日本語")
            || topic.contains("ひらがな"))
        && ![
            "history",
            "cuisine",
            "cooking",
            "architecture",
            "literature",
            "art history",
            "politics",
            "mythology",
            "food",
            "culture",
        ]
        .iter()
        .any(|w| topic.contains(w))
}

fn prompt(text: String) -> Prompt {
    Prompt {
        text,
        sub: None,
        pronunciation: None,
    }
}

fn lesson(id: String, row: usize, step: usize) -> Lesson {
    let set = &ROWS[row];
    let indices: &[usize] = match step {
        0 => &[0, 1],
        1 => &[2, 3],
        2 => &[3, 4],
        _ => &[0, 1, 2, 3, 4],
    };
    let symbols: String = indices.iter().map(|&i| set[i].0).collect();
    let sounds = indices
        .iter()
        .map(|&i| set[i].1)
        .collect::<Vec<_>>()
        .join(" · ");
    let key = indices
        .iter()
        .map(|&i| format!("{} = {}", set[i].0, set[i].1))
        .collect::<Vec<_>>()
        .join("   ");
    let evidence = Evidence {
        claim: key.clone(),
        sources: vec![
            (
                "https://www.japansociety.org.uk/rsn/lessons/resources/RSN-Resources-Hiragana.pdf"
                    .into(),
                "Japan Society and Japan Foundation · compare the hiragana chart.".into(),
            ),
            (
                "https://www.tofugu.com/japanese/learn-hiragana/".into(),
                "Tofugu · compare the vowel and K sections.".into(),
            ),
        ],
    };
    let mut cards = Vec::new();
    if step != 3 {
        for &i in indices {
            let (kana, sound) = set[i];
            let cue = if row == 0 {
                ["This is a Japanese letter called hiragana. Listen to its short sound, then say it once.",
      "This letter sounds like a short “ee”. Listen, then copy the sound.",
      "Listen for a short u. Keep your lips relaxed as you copy it.",
      "Listen to the sound. Say it once, then write the shape.",
      "This is the last vowel. Listen once and copy the short sound."][i].to_string()
            } else {
                format!(
                    "Start with {} ({}) and add a k sound at the front. Listen, then say {sound} once.",
                    ROWS[0][i].0, ROWS[0][i].1
                )
            };
            cards.push(TeachCard {
                title: format!("{kana} sounds like {sound}"),
                explanation: cue,
                example_code_or_phrase: Some(kana.to_string()),
                key_points: vec![],
                diagram_json: None,
                video: None,
                evidence: Some(Evidence {
                    claim: format!("{kana} = {sound}"),
                    ..evidence.clone()
                }),
            });
        }
    }
    cards.push(TeachCard{title:if step==3 {"Read the row".into()}else{"Try them together".into()},
  explanation:format!("Read from left to right. Say one sound per symbol. This is sound practice, so there is no sentence to translate. {sounds}."),
  example_code_or_phrase:Some(symbols.clone()),key_points:vec![key.clone()],diagram_json:None,video:None,evidence:Some(evidence)});
    if row == 0 && step == 0 {
        // Cambridge English–Japanese (love) and Takoboto entry 1150410.
        let pair = cards
            .last_mut()
            .expect("the row always ends with a combined example");
        pair.title = "Your first word".into();
        pair.explanation="Put the two sounds together. Here, あい (ai) means love. Say both sounds in order, then try writing the word yourself.".into();
        pair.key_points.push("あい (ai) means love.".into());
    }
    let target = indices[if step == 3 { 2 } else { 1 }];
    let (letter, reading) = set[target];
    let exercises = vec![
        Exercise::MultipleChoice {
            id: format!("{id}-1"),
            prompt: prompt(format!("Which symbol makes the sound “{reading}”?")),
            options: indices
                .iter()
                .map(|&i| Choice::new(set[i].0.to_string()))
                .collect(),
            correct: indices.iter().position(|&i| i == target).unwrap(),
            explanation: Some(format!("{letter} makes the sound {reading}.")),
        },
        Exercise::MatchPairs {
            id: format!("{id}-2"),
            prompt: prompt("Match each symbol with its sound.".into()),
            left: indices.iter().map(|&i| set[i].0.to_string()).collect(),
            right: indices.iter().map(|&i| set[i].1.into()).collect(),
            pairs: (0..indices.len()).map(|i| (i, i)).collect(),
            explanation: Some(key.clone()),
        },
        Exercise::TapToBuild {
            id: format!("{id}-3"),
            prompt: prompt(format!("Tap the symbols in this order: {sounds}.")),
            tiles: symbols.chars().map(|c| c.to_string()).collect(),
            expected: (0..indices.len()).collect(),
            explanation: Some(key),
        },
    ];
    Lesson {
        id,
        title: format!("{symbols} · {sounds}"),
        objective: format!("Read and write {symbols}"),
        teach_cards: cards,
        exercises,
        practical: None,
    }
}

pub fn prepend(course: &mut Course) {
    if !applies(&course.topic, &course.level) {
        return;
    }
    for (i, u) in course.units.iter_mut().enumerate() {
        u.id = (i + 3).to_string();
        for (j, l) in u.lessons.iter_mut().enumerate() {
            l.id = format!("{}-{}.{}", course.id, i + 3, j + 1);
        }
    }
    let starter = (0..2)
        .map(|row| {
            let id = (row + 1).to_string();
            Unit {
                id: id.clone(),
                title: ["Your first five sounds", "Add the K sound"][row].into(),
                title_ja: ROWS[row].iter().map(|(c, _)| *c).collect(),
                colour: ["#0D9488", "#6354BD"][row].into(),
                status: UnitStatus::Ready,
                summary: "Listen, trace and recognise one or two new symbols at a time.".into(),
                lessons: (0..4)
                    .map(|step| lesson(format!("{}-{id}.{}", course.id, step + 1), row, step))
                    .collect(),
            }
        })
        .collect::<Vec<_>>();
    course.units.splice(0..0, starter);
}

#[test]
fn anchors_beginner_japanese_without_professional_context() {
    assert!(applies("Learn Japanese", "Beginner"));
    assert!(!applies("Japanese history", "Beginner"));
    assert!(!applies("Japanese", "Intermediate"));
    let l = lesson("test".into(), 1, 3);
    assert_eq!(
        l.teach_cards[0].example_code_or_phrase.as_deref(),
        Some("かきくけこ")
    );
    assert_eq!(l.exercises.len(), 3);
    for row in 0..2 {
        let mut seen = std::collections::HashSet::new();
        for step in 0..4 {
            let count = seen.len();
            let l = lesson("t".into(), row, step);
            for c in l.teach_cards {
                seen.extend(c.example_code_or_phrase.unwrap().chars());
                assert_eq!(c.evidence.unwrap().sources.len(), 2);
            }
            assert!(seen.len() - count <= 2);
        }
        assert_eq!(seen.len(), 5);
    }
}
