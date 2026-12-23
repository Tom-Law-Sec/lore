//! Beginner safeguards shared by hosted and local providers.
use lore_core::{Choice, Course, Exercise, Lesson, PracticalTask, Prompt, TeachCard};

fn beginner(level: &str) -> bool {
    matches!(
        level.trim().to_ascii_lowercase().as_str(),
        "" | "beginner" | "absolute beginner" | "novice" | "complete beginner" | "a0" | "a1"
    )
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Flaws that let a learner score without knowing the material.
fn gives_itself_away(e: &Exercise) -> Option<&'static str> {
    let shows = |stem: &str, answer: &str| {
        let (stem_words, answer) = (words(stem), words(answer));
        // A question about printed code has to show the text it prints.
        !stem.contains(['\n', '(', '{', '='])
            && answer.iter().map(String::len).sum::<usize>() >= 4
            && stem_words.windows(answer.len()).any(|w| w == answer)
    };
    let leaks = match e {
        Exercise::MultipleChoice {
            prompt,
            options,
            correct,
            ..
        } => {
            let vague = |c: &Choice| {
                let t = c.text.to_lowercase();
                t.contains("of the above") || t.contains("of these options")
            };
            if options.iter().any(vague) {
                return Some(
                    "uses “all/none of the above”. Write a specific wrong option instead.",
                );
            }
            let answer = &options.get(*correct)?.text;
            let longest_other = options
                .iter()
                .enumerate()
                .filter(|(i, _)| i != correct)
                .map(|(_, o)| o.text.chars().count())
                .max()?;
            let length = answer.chars().count();
            if length > 40 && length > longest_other * 2 {
                return Some(
                    "has a right answer far longer than the others. Make the options alike in length and detail.",
                );
            }
            shows(&prompt.text, answer)
                && !options
                    .iter()
                    .enumerate()
                    .any(|(i, o)| i != *correct && shows(&prompt.text, &o.text))
        }
        Exercise::FillBlank {
            prompt,
            before,
            after,
            accept,
            ..
        } => accept
            .iter()
            .any(|a| shows(&format!("{} {before} {after}", prompt.text), a)),
        Exercise::TypeAnswer { prompt, accept, .. } => {
            accept.iter().any(|a| shows(&prompt.text, a))
        }
        _ => false,
    };
    leaks.then_some("shows its own answer. Reword it so the learner has to recall it.")
}

// The title, learning objective, evidence, diagrams and feedback are not instruction.
// Require an answer anchor on the cards and reject new jargon in the question.
pub fn review(level: &str, l: &Lesson) -> Result<(), String> {
    for card in &l.teach_cards {
        for part in std::iter::once(&card.explanation).chain(&card.key_points) {
            let text = part.to_lowercase();
            if [
                "two independent sources",
                "sources were supplied",
                "sources provided",
                "provided excerpts",
                "cited snippets",
                "wikipedia says",
                "according to the sources",
                "retrieved snippets",
                "[source",
                "[1]",
            ]
            .iter()
            .any(|phrase| text.contains(phrase))
            {
                return Err("Explain directly. Remove research commentary, citations and reference numbers from learner text. Use only the private evidence field.".into());
            }
        }
    }
    for (i, e) in l.exercises.iter().enumerate() {
        if let Some(flaw) = gives_itself_away(e) {
            return Err(format!("Question {} {flaw}", i + 1));
        }
    }
    if !beginner(level) {
        return Ok(());
    }
    let mut body = String::new();
    for c in &l.teach_cards {
        for part in std::iter::once(&c.explanation)
            .chain(c.example_code_or_phrase.iter())
            .chain(&c.key_points)
        {
            body.push(' ');
            body.push_str(part);
        }
    }
    let taught = words(&body);
    let known = |s: &str| {
        let tokens = words(s);
        if tokens.is_empty() {
            return !s.trim().is_empty() && body.contains(s.trim());
        }
        if taught.windows(tokens.len()).any(|w| w == tokens) {
            return true;
        }
        // Permit inflection and paraphrase for longer answers. Keep short recall exact.
        let terms: Vec<_> = tokens.iter().filter(|w| w.len() > 3).collect();
        tokens.len() > 3
            && !terms.is_empty()
            && terms.iter().filter(|w| taught.contains(w)).count() * 4 >= terms.len() * 3
    };
    for (i, e) in l.exercises.iter().enumerate() {
        let (stem, grounded) = match e {
            Exercise::MultipleChoice {
                prompt,
                options,
                correct,
                ..
            } => (
                prompt.text.clone(),
                options.get(*correct).is_some_and(|x| known(&x.text)),
            ),
            Exercise::FillBlank {
                prompt,
                before,
                after,
                accept,
                ..
            } => (
                format!("{} {before} {after}", prompt.text),
                accept.iter().any(|a| known(a)),
            ),
            Exercise::TypeAnswer { prompt, accept, .. } => {
                (prompt.text.clone(), accept.iter().any(|a| known(a)))
            }
            Exercise::MatchPairs {
                prompt,
                left,
                right,
                ..
            } => (
                prompt.text.clone(),
                left.iter().chain(right).all(|s| known(s)),
            ),
            Exercise::TapToBuild { prompt, tiles, .. } => {
                (prompt.text.clone(), tiles.iter().all(|s| known(s)))
            }
            Exercise::ReorderLines { prompt, lines, .. } => {
                (prompt.text.clone(), lines.iter().all(|s| known(s)))
            }
        };
        if !grounded {
            return Err(format!(
                "Question {} needs an answer explicitly shown in a card. Use a short exact answer from a worked example.",
                i + 1
            ));
        }
        let instructions = "which where these those following correct choose answer sentence complete statement example lesson question missing blank according given described select match order means change write would happens using result first about below above should based after before during called shown phrase correspond program output";
        let unknown = words(&stem)
            .into_iter()
            .filter(|w| {
                !taught.contains(w)
                    && !instructions.split_whitespace().any(|s| s == w)
                    && w.len() >= 5
                    && w.is_ascii()
            })
            .collect::<Vec<_>>();
        if unknown.len() >= 3 || unknown.iter().any(|w| w.len() >= 9) {
            return Err(format!(
                "Question {} introduces unfamiliar vocabulary ({}) — explain it in the worked example or simplify the question.",
                i + 1,
                unknown.join(", ")
            ));
        }
    }
    Ok(())
}

#[derive(serde::Deserialize)]
struct Section {
    title: String,
    subtitle: String,
    lessons: Vec<Demo>,
}

#[derive(serde::Deserialize)]
struct Demo {
    name: String,
    chapter: String,
    intro: String,
    code: String,
    trace: String,
    result_note: String,
    output: String,
    wrong: [String; 2],
    question: String,
    answer: String,
    alts: [String; 2],
    change: String,
    why: String,
    other: String,
    practice: String,
    expected: String,
}

fn curriculum() -> &'static [Section] {
    static DATA: std::sync::OnceLock<Vec<Section>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        [
            include_str!("../lessons/rust-1.json"),
            include_str!("../lessons/rust-6.json"),
            include_str!("../lessons/rust-9.json"),
        ]
        .into_iter()
        .flat_map(|data| {
            serde_json::from_str::<Vec<Section>>(data).expect("tested Rust curriculum")
        })
        .collect()
    })
}

fn card(title: &str, explanation: &str, example: &str) -> TeachCard {
    TeachCard {
        title: title.into(),
        explanation: explanation.into(),
        example_code_or_phrase: (!example.is_empty()).then(|| example.into()),
        key_points: vec![],
        diagram_json: None,
        video: None,
        evidence: None,
    }
}

fn demo_lesson(course: &str, id: String, d: &Demo, position: usize) -> Lesson {
    let ask = |i: usize, p: &str, answer: &str, wrong: &[String], why: &str| {
        let mut options: Vec<_> = wrong.iter().map(Choice::new).collect();
        let correct = (position + i * 2) % (options.len() + 1);
        options.insert(correct, Choice::new(answer));
        Exercise::MultipleChoice {
            id: format!("{id}-ex-{i}"),
            prompt: Prompt {
                text: p.into(),
                sub: None,
                pronunciation: None,
            },
            options,
            correct,
            explanation: Some(why.into()),
        }
    };
    let (answer, reason) = d.why.split_once(". ").expect("verified variation");
    let exercises = vec![
        ask(0, &d.question, &d.answer, &d.alts, &d.intro),
        ask(
            1,
            &format!("What does this program print?\n\n{}", d.code),
            &d.output,
            &d.wrong,
            &d.result_note,
        ),
        // The change is meaningless without the program it changes.
        ask(
            2,
            &format!("{}\n\n{}", d.change, d.code),
            answer,
            std::slice::from_ref(&d.other),
            reason,
        ),
    ];
    let (vid, author, start, end, duration, video_title) = match d.chapter.as_str() {
        "intro" => (
            "CsU8qvhdFmg",
            "OXYY Official",
            0,
            84,
            "1:24",
            "What is Rust?",
        ),
        "main" => (
            "Eq3R7Q6ok08",
            "theaimart",
            232,
            378,
            "2:03:17",
            "Hello World and fn main",
        ),
        "if" => (
            "Eq3R7Q6ok08",
            "theaimart",
            526,
            660,
            "2:03:17",
            "How if and else work",
        ),
        t => {
            let offset = t.split(':').fold(0u32, |secs, v| {
                secs * 60 + v.parse::<u32>().expect("verified chapter")
            });
            (
                "BpPEoZW5IiY",
                "freeCodeCamp.org",
                offset,
                offset + 120,
                "13:59:09",
                "Learn Rust Programming",
            )
        }
    };
    let mut demo = card("Read the program", &d.trace, &d.code);
    let note = format!("Listen for the idea behind this question. {}", d.question);
    demo.video = Some(lore_core::VideoSnippet {
        id: format!("{id}-demo"),
        course_id: course.into(),
        lesson_id: id.clone(),
        title: video_title.into(),
        creator: author.into(),
        video_id: vid.into(),
        start_secs: start,
        end_secs: end,
        full_duration_label: duration.into(),
        why_relevant: note.clone(),
        notes: vec![note],
    });
    let cards = vec![
        card(&d.name, &d.intro, ""),
        demo,
        card("What the program prints", &d.result_note, &d.output),
        card(&d.change, &d.why, ""),
    ];
    let practical = PracticalTask {
        title: d.name.clone(),
        instructions: format!("{}\n\nExpected output\n{}", d.practice, d.expected),
        filename: "main.rs".into(),
        expected_stdout: Some(d.expected.clone()),
        starter_code: d.code.clone(),
        required_tokens: vec![],
        success_hint: "Run the original first, then compare your result with the expected output."
            .into(),
    };
    Lesson {
        id,
        title: d.name.clone(),
        objective: d
            .practice
            .split(". ")
            .next()
            .unwrap_or(&d.practice)
            .to_string(),
        teach_cards: cards,
        exercises,
        practical: Some(practical),
    }
}

// New personalised outlines retain the provider's plan beyond the introductory unit.
// Upgrade only the matching older outline. Remapping by position preserves lesson links.
pub fn rust_start(course: &mut Course, new: bool) {
    if !beginner(&course.level)
        || !matches!(
            course.topic.trim().to_ascii_lowercase().as_str(),
            "rust"
                | "rust programming"
                | "rust programming language"
                | "learn rust"
                | "rust language"
        )
    {
        return;
    }
    let Some(first) = course.units.first().and_then(|u| u.lessons.first()) else {
        return;
    };
    if !new
        && first.title != "What Rust Is For: Performance, Type Safety, Memory Safety"
        && !(first.title == "What is Rust?" && first.objective.contains("game title"))
    {
        return;
    }
    let sections = curriculum();
    let full = !new
        && course.units.len() == sections.len()
        && course.units[1].title == "Unit 2 — Variables, Types, and the Basics of Expression"
        && course.units[11].title == "Unit 12 — Capstone: Building a Small Safe Rust Program"
        && course
            .units
            .iter()
            .zip(sections)
            .all(|(u, s)| u.lessons.len() == s.lessons.len());
    for (idx, (unit, section)) in course
        .units
        .iter_mut()
        .zip(sections)
        .take(if full { sections.len() } else { 1 })
        .enumerate()
    {
        unit.title = section.title.clone();
        unit.title_ja = section.subtitle.clone();
        unit.summary = section.subtitle.clone();
        unit.status = lore_core::UnitStatus::Ready;
        unit.lessons = section
            .lessons
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let id = unit
                    .lessons
                    .get(i)
                    .map(|l| l.id.clone())
                    .unwrap_or_else(|| format!("{}-{}.{}", course.id, idx + 1, i + 1));
                demo_lesson(&course.id, id, d, idx + i)
            })
            .collect();
    }
}

#[test]
fn rejects_questions_that_give_themselves_away() {
    let ask = |text: &str, options: &[&str], correct| Exercise::MultipleChoice {
        id: "q".into(),
        prompt: Prompt {
            text: text.into(),
            sub: None,
            pronunciation: None,
        },
        options: options.iter().map(|o| Choice::new(*o)).collect(),
        correct,
        explanation: None,
    };
    let fair = ask(
        "What does a router do?",
        &["Joins networks", "Stores files"],
        0,
    );
    assert_eq!(gives_itself_away(&fair), None);
    let code = "What does this print?\n\nprintln!(\"Hello there\");";
    assert_eq!(
        gives_itself_away(&ask(code, &["Hello there", "Nothing"], 0)),
        None
    );
    for bad in [
        ask("Which one?", &["Joins networks", "All of the above"], 1),
        ask(
            "Which device is the network router?",
            &["router", "printer"],
            0,
        ),
        ask(
            "What does it do?",
            &[
                "It forwards packets between separate networks using a routing table",
                "It prints",
            ],
            0,
        ),
    ] {
        assert!(gives_itself_away(&bad).is_some(), "{bad:?}");
    }
}

#[test]
fn rejects_untaught_recall_and_jargon() {
    let mut l = Lesson {
        id: "1".into(),
        title: "memory safety".into(),
        objective: String::new(),
        practical: None,
        teach_cards: vec![card("Safety", "Rust is a programming language.", "Hello")],
        exercises: vec![Exercise::FillBlank {
            id: "q".into(),
            prompt: Prompt {
                text: "Complete the sentence".into(),
                sub: None,
                pronunciation: None,
            },
            before: "The goal of ".into(),
            after: " prevents use-after-free and buffer overflow bugs".into(),
            accept: vec!["memory safety".into()],
            explanation: None,
        }],
    };
    assert!(review("Beginner", &l).is_err());
    l.teach_cards[0]
        .explanation
        .push_str(" Memory safety protects data.");
    assert!(review("Beginner", &l).is_err());
    l.teach_cards[0]
        .explanation
        .push_str(" This prevents use-after-free and buffer overflow bugs.");
    assert!(review("Beginner", &l).is_ok());
    assert!(review("Advanced", &l).is_ok());
}

#[test]
fn rust_intro_preserves_progress_and_models_the_lab() {
    let mut c = lore_core::course();
    c.topic = "Rust Programming Language".into();
    c.level = "Beginner".into();
    let id = c.units[0].lessons[0].id.clone();
    c.units[0].lessons[0].title =
        "What Rust Is For: Performance, Type Safety, Memory Safety".into();
    rust_start(&mut c, false);
    let first = &c.units[0].lessons[0];
    assert_eq!(first.id, id);
    assert_eq!(first.title, "What is Rust?");
    assert_eq!(first.exercises.len(), 3);
    assert_eq!(
        first.teach_cards[1]
            .example_code_or_phrase
            .as_ref()
            .unwrap(),
        &first.practical.as_ref().unwrap().starter_code
    );
    let copy = c.clone();
    rust_start(&mut c, false);
    assert_eq!(copy, c);
}

#[test]
fn rust_coverage() {
    let mut count = 0;
    for section in curriculum() {
        for d in &section.lessons {
            let l = demo_lesson("rust", format!("{count}"), d, count);
            assert!(l.teach_cards[1].video.is_some());
            assert_eq!(
                l.teach_cards[1].example_code_or_phrase.as_ref().unwrap(),
                &l.practical.as_ref().unwrap().starter_code
            );
            assert_ne!(d.expected, d.output);
            assert_eq!(l.exercises.len(), 3);
            let Exercise::MultipleChoice { prompt, .. } = &l.exercises[2] else {
                panic!()
            };
            assert!(prompt.text.ends_with(&d.code), "{}", d.name);
            for e in l.exercises {
                let Exercise::MultipleChoice {
                    options, correct, ..
                } = e
                else {
                    panic!()
                };
                assert!(correct < options.len());
                let texts: std::collections::HashSet<_> =
                    options.iter().map(|o| o.text.to_lowercase()).collect();
                assert_eq!(texts.len(), options.len(), "{}", d.name);
            }
            count += 1;
        }
    }
    assert_eq!(count, 52);
}
