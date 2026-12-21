//! Search separately for each format. A listing is a recommendation, never evidence.
use lore_core::{Course, CourseLibraryItem as Item};
use serde_json::Value;
use std::time::Duration;

pub fn cost(text: &str) -> &'static str {
    let t = text.to_lowercase();
    let free = t == "free"
        || [
            "free course",
            "free access",
            "open access",
            "free to use",
            "free online",
            "completely free",
            "100% free",
            "free of charge",
        ]
        .iter()
        .any(|k| t.contains(k));
    let paid = t == "paid"
        || [
            "buy now",
            "paid course",
            "subscription required",
            "purchase this",
            "add to cart",
            "per month",
        ]
        .iter()
        .any(|k| t.contains(k))
        || t.chars()
            .zip(t.chars().skip(1))
            .any(|(a, b)| "$£€".contains(a) && b.is_ascii_digit());
    match (free, paid) {
        (true, false) if !t.contains("trial") => "FREE",
        (false, true) if !t.contains("free trial") => "PAID",
        _ => "CHECK ACCESS",
    }
}

fn add(items: &mut Vec<Item>, i: Item) {
    if !items.iter().any(|x| {
        x.url.trim_end_matches('/') == i.url.trim_end_matches('/')
            || x.title.eq_ignore_ascii_case(&i.title)
    }) {
        items.push(i);
    }
}

pub fn extend(c: &mut Course, results: &[Item]) {
    if matches!(
        c.topic.to_lowercase().trim(),
        "rust" | "rust programming language" | "rust programming" | "learn rust" | "rust language"
    ) {
        for (title, desc, kind, cost, level, url) in [
            (
                "Rustlings",
                "Fix small programs alongside the Rust Book. Start with the introduction exercises.",
                "Practice",
                "FREE",
                "Beginner",
                "https://rustlings.rust-lang.org/",
            ),
            (
                "Rust in Action",
                "Tim McNamara explains how real programs use memory, files and networks. Try it after the basics.",
                "Books",
                "PAID",
                "Intermediate",
                "https://www.manning.com/books/rust-in-action",
            ),
            (
                "Ultimate Rust Crash Course",
                "A guided video course with hands-on exercises by Nathan Stocks. Check current enrolment options.",
                "Courses",
                "PAID",
                "Beginner",
                "https://www.udemy.com/course/ultimate-rust-crash-course/",
            ),
            (
                "Exercism · Rust",
                "Solve short challenges and compare approaches after practising the same idea in Lore.",
                "Practice",
                "FREE",
                "All",
                "https://exercism.org/tracks/rust/",
            ),
            (
                "Rust Playground",
                "Run a short example in your browser and inspect compiler messages.",
                "Apps",
                "FREE",
                "All",
                "https://play.rust-lang.org/",
            ),
            (
                "Rust for Rustaceans",
                "Jon Gjengset explores idiomatic Rust, traits and API design once you know the fundamentals.",
                "Books",
                "PAID",
                "Advanced",
                "https://nostarch.com/rust-rustaceans",
            ),
        ] {
            add(
                &mut c.library_items,
                Item {
                    title: title.into(),
                    desc: desc.into(),
                    cost: cost.into(),
                    kind: kind.into(),
                    level: level.into(),
                    url: url.into(),
                },
            );
        }
    }
    for i in results {
        add(&mut c.library_items, i.clone());
    }
    for v in c
        .units
        .iter()
        .flat_map(|u| &u.lessons)
        .flat_map(|l| &l.teach_cards)
        .filter_map(|t| t.video.as_ref())
        .take(3)
    {
        if c.library_items.iter().any(|i| i.url.contains(&v.video_id)) {
            continue;
        }
        add(
            &mut c.library_items,
            Item {
                title: v.title.clone(),
                desc: format!("{} · {}", v.creator, v.clip_window_label()),
                cost: "CHECK ACCESS".into(),
                kind: "Video".into(),
                level: c.level.clone(),
                url: v.youtube_url(),
            },
        );
    }
}

fn listing(row: &Value, topic: &str, kind: &str) -> Option<Item> {
    let mut url = reqwest::Url::parse(row["url"].as_str()?).ok()?;
    let domain = url.domain()?.to_string();
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || !domain.contains('.')
        || domain.ends_with(".local")
        || url.as_str().len() > 450
    {
        return None;
    }
    url.set_fragment(None);
    let title = row["title"].as_str()?.trim();
    let desc = row["content"].as_str()?.trim();
    let text = format!("{title} {desc}").to_lowercase();
    if title.is_empty()
        || desc.len() < 30
        || ["torrent", "cracked", "coupon code", "pirated"]
            .iter()
            .any(|x| text.contains(x))
    {
        return None;
    }
    let lower = topic.to_lowercase();
    if !lower
        .split_whitespace()
        .filter(|w| {
            ![
                "learn",
                "the",
                "for",
                "beginner",
                "introduction",
                "to",
                "language",
                "programming",
            ]
            .contains(w)
        })
        .any(|w| text.contains(w))
    {
        return None;
    }
    let signals: &[&str] = match kind {
        "Books" => &["book", "isbn", "paperback", "hardcover", "ebook"],
        "Courses" => &["course", "enroll", "enrol", "curriculum"],
        "Practice" => &["practice", "exercises", "challenges", "workbook", "quiz"],
        "Apps" => &[
            " app ",
            " apps ",
            "android",
            "ios",
            "simulator",
            "playground",
        ],
        _ => &["video", "lecture", "playlist", "youtube"],
    };
    if !signals.iter().any(|w| text.contains(w)) {
        return None;
    }
    Some(Item {
        title: title.chars().take(105).collect(),
        desc: desc.chars().take(185).collect(),
        url: url.to_string(),
        cost: cost(&text).into(),
        level: "All".into(),
        kind: kind.into(),
    })
}

// UK catalogue metadata only. Link to the listing; don't embed artwork or previews.
fn book(row: &Value, topic: &str) -> Option<Item> {
    let url = reqwest::Url::parse(row["trackViewUrl"].as_str()?).ok()?;
    if url.scheme() != "https"
        || url.host_str() != Some("books.apple.com")
        || !url.path().starts_with("/gb/book/")
    {
        return None;
    }
    let title = row["trackName"].as_str()?.trim();
    let author = row["artistName"].as_str()?.trim();
    let name = title.to_lowercase();
    let topic = topic.to_lowercase();
    let mut terms = topic.split_whitespace().filter(|t| {
        ![
            "the",
            "language",
            "programming",
            "introduction",
            "to",
            "learn",
            "for",
            "in",
            "and",
            "of",
            "beginner",
            "beginners",
        ]
        .contains(t)
    });
    if title.is_empty() || author.is_empty() || !terms.any(|term| name.contains(term)) {
        return None;
    }
    let cost = match row["price"].as_f64() {
        Some(p) if p > 0.0 => "PAID",
        Some(0.0) => "FREE",
        _ => "CHECK ACCESS",
    };
    Some(Item {
        title: title.chars().take(105).collect(),
        desc: format!(
            "{} · Apple Books UK. Check device compatibility and current price.",
            author.chars().take(90).collect::<String>()
        ),
        url: url.to_string(),
        cost: cost.into(),
        kind: "Books".into(),
        level: "All".into(),
    })
}

fn books(rows: &[Value], topic: &str) -> Vec<Item> {
    let candidates: Vec<_> = rows.iter().filter_map(|row| book(row, topic)).collect();
    let mut out = Vec::new();
    // Store results often group trials or free introductions ahead of all paid editions.
    for cost in ["FREE", "PAID"] {
        if let Some(i) = candidates.iter().find(|i| i.cost == cost) {
            add(&mut out, i.clone());
        }
    }
    for i in candidates {
        if !out.iter().any(|old| old.desc == i.desc) {
            add(&mut out, i);
        }
        if out.len() >= 3 {
            break;
        }
    }
    out
}

fn search_term(topic: &str) -> String {
    let key = topic.trim().to_lowercase();
    let languages = "english spanish japanese french korean russian arabic hindi german italian turkish portuguese mandarin chinese bengali vietnamese indonesian urdu thai swedish polish finnish danish norwegian czech hebrew greek dutch tagalog gujarati marathi persian swahili cantonese tamil punjabi telugu malay ukrainian";
    if languages.split_whitespace().any(|s| s == key) {
        format!("{topic} language learning")
    } else if matches!(
        key.as_str(),
        "rust" | "python" | "java" | "go" | "ruby" | "swift" | "kotlin"
    ) {
        format!("{topic} programming")
    } else {
        topic.to_owned()
    }
}

pub async fn discover(base: &str, topic: &str) -> Vec<Item> {
    let term = search_term(topic);
    let client = reqwest::Client::new();
    let mut out = Vec::new();
    if !cfg!(test)
        && let Ok(resp) = client
            .get("https://itunes.apple.com/search")
            .query(&[
                ("term", term.as_str()),
                ("country", "gb"),
                ("media", "ebook"),
                ("limit", "18"),
            ])
            .timeout(Duration::from_secs(6))
            .send()
            .await
        && let Ok(bytes) = resp.bytes().await
        && let Ok(body) = serde_json::from_slice::<Value>(&bytes)
        && let Some(rows) = body["results"].as_array()
    {
        out = books(rows, topic);
    }
    let mut hosts = std::collections::HashSet::new();
    for (kind, q) in [
        ("Books", "textbook publisher paperback buy ISBN"),
        ("Courses", "paid online course price enroll"),
        ("Practice", "free interactive practice exercises"),
        ("Apps", "learning apps simulator"),
        ("Video", "university video lectures playlist"),
        ("Books", "free open access textbook"),
    ] {
        let Ok(response) = client
            .get(format!("{base}/search"))
            .query(&[("q", format!("{term} {q}")), ("format", "json".into())])
            .timeout(Duration::from_secs(5))
            .send()
            .await
        else {
            continue;
        };
        let Ok(body) = response.json::<Value>().await else {
            continue;
        };
        let Some(rows) = body["results"].as_array() else {
            continue;
        };
        let mut count = 0;
        for row in rows.iter().take(12) {
            if let Some(i) = listing(row, topic, kind)
                && let Ok(url) = reqwest::Url::parse(&i.url)
                && hosts.insert(
                    url.host_str()
                        .unwrap_or("")
                        .trim_start_matches("www.")
                        .to_owned(),
                )
            {
                add(&mut out, i);
                count += 1;
                if count == 2 {
                    break;
                }
            }
        }
    }
    out
}

#[test]
fn distinguishes_price_and_access() {
    assert_eq!(cost("free trial then $45 per month"), "CHECK ACCESS");
    let item = serde_json::json!({"trackViewUrl":"https://books.apple.com/gb/book/rust/id1","trackName":"Learning Rust","artistName":"Teacher","price":16.99});
    assert_eq!(book(&item, "Rust programming").unwrap().cost, "PAID");
    assert!(book(&item, "Spanish").is_none());
    assert_eq!(cost("unlisted"), "CHECK ACCESS");
    assert_eq!(cost("Buy now £30"), "PAID");
    assert_eq!(cost("free online textbook"), "FREE");
    assert!(listing(&serde_json::json!({"url":"https://example.org/book","title":"Algebra","content":"A paperback textbook for starting out with algebra."}),"Japanese","Books").is_none());
}

#[test]
fn catalogue_reserves_both_access_levels() {
    let rows: Vec<_>=(0..6).map(|id|serde_json::json!({"trackViewUrl":format!("https://books.apple.com/gb/book/topic/id{id}"),"trackName":format!("Japanese {id}"),"artistName":format!("A{id}"),"price":if id==5{8}else{0}})).collect();
    let results = books(&rows, "Japanese");
    assert_eq!(results.len(), 3);
    assert_eq!(results[0].cost, "FREE");
    assert_eq!(results[1].cost, "PAID");
    assert_eq!(search_term("Japanese"), "Japanese language learning");
}
