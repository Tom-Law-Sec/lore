//! Curated video-snippet clips with NewPipe playback and YouTube links
//! URLs (`lore-core`). Avoids forcing learners to scrub through multi-hour
//! tutorials — each snippet links directly to `[start_secs, end_secs]` with notes.

use serde::{Deserialize, Serialize};

/// A focused timestamped clip extracted from a free tutorial video.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct VideoSnippet {
    pub id: String,
    pub course_id: String,
    pub lesson_id: String,
    pub title: String,
    pub creator: String,
    pub video_id: String,
    pub start_secs: u32,
    pub end_secs: u32,
    pub full_duration_label: String,
    pub why_relevant: String,
    pub notes: Vec<String>,
}

fn fmt_mm_ss(secs: u32) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

impl VideoSnippet {
    /// Human-readable clip window, e.g. `"14:20 – 19:45 (5m 25s)"`.
    pub fn clip_window_label(&self) -> String {
        if self.end_secs <= self.start_secs {
            return "Full video".into();
        }
        let dur = self.end_secs.saturating_sub(self.start_secs);
        let dm = dur / 60;
        let ds = dur % 60;
        format!(
            "{} – {} ({dm}m {ds:02}s)",
            fmt_mm_ss(self.start_secs),
            fmt_mm_ss(self.end_secs)
        )
    }

    /// Use a configured Piped instance only when explicitly selected.
    pub fn piped_url(&self, instance: Option<&str>) -> Option<String> {
        instance
            .map(str::trim)
            .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
            .map(|s| {
                format!(
                    "{}/embed/{}?t={}",
                    s.trim_end_matches('/'),
                    self.video_id,
                    self.start_secs
                )
            })
    }

    pub fn youtube_url(&self) -> String {
        format!("https://youtu.be/{}?t={}", self.video_id, self.start_secs)
    }
}

/// Curated starter timestamped snippets per course domain.
pub fn seed_video_snippets(course_id: &str, topic: &str) -> Vec<VideoSnippet> {
    let lower = format!("{course_id} {topic}").to_lowercase();
    if lower.contains("rust") {
        vec![
            VideoSnippet {
                id: "vid-rust-ownership".into(),
                course_id: course_id.into(),
                lesson_id: "1.1".into(),
                title: "Ownership & move semantics (visual clip)".into(),
                creator: "Let's Get Rusty".into(),
                video_id: "VFIOSWy93H0".into(),
                start_secs: 185,
                end_secs: 470,
                full_duration_label: "16m full video".into(),
                why_relevant: "Focuses strictly on stack vs heap moves so you skip intro fluff."
                    .into(),
                notes: vec![
                    "Every value has exactly one owner at a time.".into(),
                    "Assigning a heap `String` moves ownership rather than deep-copying.".into(),
                    "Values are dropped automatically when their owner leaves scope.".into(),
                ],
            },
            VideoSnippet {
                id: "vid-rust-borrowing".into(),
                course_id: course_id.into(),
                lesson_id: "1.2".into(),
                title: "References & borrowing rules".into(),
                creator: "Let's Get Rusty".into(),
                video_id: "VFIOSWy93H0".into(),
                start_secs: 475,
                end_secs: 760,
                full_duration_label: "16m full video".into(),
                why_relevant: "Pairs directly with your practical borrow-checker lab.".into(),
                notes: vec![
                    "Many immutable refs (`&T`) OR one mutable ref (`&mut T`) at a time.".into(),
                    "References must never outlive the data they point to.".into(),
                ],
            },
        ]
    } else if lower.contains("c++") || lower.contains("cpp") {
        vec![VideoSnippet {
            id: "vid-cpp-pointers".into(),
            course_id: course_id.into(),
            lesson_id: "1.1".into(),
            title: "Pointers & references without the confusion".into(),
            creator: "The Cherno".into(),
            video_id: "DTxHyVn0ODg".into(),
            start_secs: 120,
            end_secs: 455,
            full_duration_label: "17m full video".into(),
            why_relevant: "Shows raw memory addresses live in the debugger before smart pointers."
                .into(),
            notes: vec![
                "A pointer is just an integer holding a memory address.".into(),
                "Prefer `std::unique_ptr` over raw `new`/`delete` in modern C++.".into(),
            ],
        }]
    } else if lower.contains("wireshark") || lower.contains("network") || lower.contains("cyber") {
        vec![VideoSnippet {
            id: "vid-ws-filters".into(),
            course_id: course_id.into(),
            lesson_id: "1.1".into(),
            title: "Wireshark display filters in practice".into(),
            creator: "NetworkChuck".into(),
            video_id: "lb1Dw0elw0Q".into(),
            start_secs: 420,
            end_secs: 720,
            full_duration_label: "32m full video".into(),
            why_relevant:
                "Jumps straight to real HTTP/DNS filtering instead of install walkthrough.".into(),
            notes: vec![
                "Use display filters (`tcp.port == 80`) to slice already-captured pcaps.".into(),
                "Follow TCP Stream reconstructs readable request/response exchanges.".into(),
            ],
        }]
    } else {
        vec![
            VideoSnippet {
                id: "vid-jp-greetings".into(),
                course_id: course_id.into(),
                lesson_id: "1.1".into(),
                title: "Natural pitch & timing for everyday greetings".into(),
                creator: "Japanese Ammo with Misa".into(),
                video_id: "rGrBHiuPlT0".into(),
                start_secs: 90,
                end_secs: 360,
                full_duration_label: "14m full video".into(),
                why_relevant: "Hear native pacing for konnichiwa, ohayou, and konbanwa only."
                    .into(),
                notes: vec![
                    "こんにちは (konnichiwa): neutral daytime greeting.".into(),
                    "おはようございます (ohayou gozaimasu): polite morning form.".into(),
                ],
            },
            VideoSnippet {
                id: "vid-jp-polite".into(),
                course_id: course_id.into(),
                lesson_id: "1.2".into(),
                title: "Sumimasen vs arigatou in real situations".into(),
                creator: "Japanese Ammo with Misa".into(),
                video_id: "rGrBHiuPlT0".into(),
                start_secs: 365,
                end_secs: 610,
                full_duration_label: "14m full video".into(),
                why_relevant: "Clarifies when to use すみません (sumimasen) to get attention."
                    .into(),
                notes: vec![
                    "すみません (sumimasen) works as excuse me, sorry, and polite thanks.".into(),
                ],
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_snippet_keeps_youtube_separate() {
        let v = seed_video_snippets("rust", "Rust ownership").remove(0);
        assert_eq!(v.clip_window_label(), "3:05 – 7:50 (4m 45s)");
        assert!(v.piped_url(None).is_none());
        assert_eq!(v.youtube_url(), "https://youtu.be/VFIOSWy93H0?t=185");
        assert_eq!(
            v.piped_url(Some("https://piped.example.org/")).unwrap(),
            "https://piped.example.org/embed/VFIOSWy93H0?t=185"
        );
    }
}
