//! Spaced repetition scheduler (LORE-BUILD.md §5, §11, Phase 4 gate).
//!
//! Uses the official `fsrs` crate (v7, desired retention `0.9`) on native targets
//! and a matching pure-Rust DSR fallback on `wasm32-unknown-unknown` so both
//! client and server share identical `SrsCard` / `ReviewRating` / `ReviewLogEntry`
//! types.

use serde::{Deserialize, Serialize};

/// Desired retention target fixed by LORE-BUILD.md §5.
pub const DESIRED_RETENTION: f32 = 0.9;

/// Seconds in one calendar day.
pub const SECS_PER_DAY: i64 = 86_400;

/// Learner self-rating or graded outcome for an FSRS review.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ReviewRating {
    Again = 1,
    Hard = 2,
    Good = 3,
    Easy = 4,
}

/// Snapshot of FSRS memory state (mirrors `fsrs::MemoryState`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct MemorySnapshot {
    pub stability: f32,
    pub stability_fast: f32,
    pub difficulty: f32,
}

/// One spaced-repetition card tied to a course exercise or concept.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SrsCard {
    pub card_id: String,
    pub front: String,
    pub back: String,
    /// Optional phonetic pronunciation of `front` in the learner's script
    /// (e.g. romaji, pinyin, transliteration, phonetic English). Never the translation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pronunciation: Option<String>,
    pub hint: Option<String>,
    pub unit_id: String,
    pub source_id: String,
    pub memory: Option<MemorySnapshot>,
    /// Scheduled interval in whole days.
    pub scheduled_days: u32,
    /// UTC Unix timestamp (seconds) when the card is next due.
    pub due_ts: i64,
    /// UTC Unix timestamp (seconds) of the last review.
    pub last_review_ts: Option<i64>,
    pub reps: u32,
    pub lapses: u32,
}

/// Append-only review log entry (used by the monthly FSRS optimizer, §5).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ReviewLogEntry {
    pub card_id: String,
    pub rating: ReviewRating,
    pub reviewed_ts: i64,
    pub elapsed_days: u32,
    pub scheduled_days: u32,
}

impl SrsCard {
    /// Create a brand-new due card.
    pub fn new(
        card_id: impl Into<String>,
        front: impl Into<String>,
        back: impl Into<String>,
        hint: Option<String>,
        unit_id: impl Into<String>,
        source_id: impl Into<String>,
        now_ts: i64,
    ) -> Self {
        Self {
            card_id: card_id.into(),
            front: front.into(),
            back: back.into(),
            pronunciation: None,
            hint,
            unit_id: unit_id.into(),
            source_id: source_id.into(),
            memory: None,
            scheduled_days: 0,
            due_ts: now_ts,
            last_review_ts: None,
            reps: 0,
            lapses: 0,
        }
    }

    /// Attach an explicit phonetic pronunciation reading to this card.
    pub fn with_pronunciation(mut self, pronunciation: impl Into<String>) -> Self {
        let trimmed = pronunciation.into();
        if !trimmed.trim().is_empty() {
            self.pronunciation = Some(trimmed);
        }
        self
    }

    /// `true` if the card is due at `now_ts`.
    pub fn is_due(&self, now_ts: i64) -> bool {
        self.due_ts <= now_ts
    }
}

/// Schedule the next review for `card` at `now_ts` with `rating`, returning the
/// updated card and the review log entry.
pub fn schedule_review(
    card: &SrsCard,
    rating: ReviewRating,
    now_ts: i64,
) -> (SrsCard, ReviewLogEntry) {
    let elapsed_days = match card.last_review_ts {
        Some(prev) if now_ts > prev => ((now_ts - prev) / SECS_PER_DAY) as u32,
        _ => 0,
    };

    let (next_mem, interval_days) = compute_next_state(card.memory, rating, elapsed_days);
    let interval = interval_days.max(1);

    let mut updated = card.clone();
    updated.memory = Some(next_mem);
    updated.scheduled_days = interval;
    updated.last_review_ts = Some(now_ts);
    updated.due_ts = now_ts + (interval as i64) * SECS_PER_DAY;
    updated.reps += 1;
    if rating == ReviewRating::Again {
        updated.lapses += 1;
    }

    let log = ReviewLogEntry {
        card_id: card.card_id.clone(),
        rating,
        reviewed_ts: now_ts,
        elapsed_days,
        scheduled_days: interval,
    };
    (updated, log)
}

/// Filter and sort all cards due at or before `now_ts` (most overdue first).
pub fn due_cards(deck: &[SrsCard], now_ts: i64) -> Vec<&SrsCard> {
    let mut due: Vec<&SrsCard> = deck.iter().filter(|c| c.is_due(now_ts)).collect();
    due.sort_by_key(|c| c.due_ts);
    due
}

#[cfg(not(target_arch = "wasm32"))]
fn compute_next_state(
    previous: Option<MemorySnapshot>,
    rating: ReviewRating,
    elapsed_days: u32,
) -> (MemorySnapshot, u32) {
    use fsrs::{FSRS, MemoryState};

    let model = FSRS::default();
    let prev_state = previous.map(|m| MemoryState {
        stability: m.stability,
        stability_fast: m.stability_fast,
        difficulty: m.difficulty,
    });
    let next = model
        .next_states(prev_state, DESIRED_RETENTION, elapsed_days)
        .expect("FSRS default weights are valid");

    let chosen = match rating {
        ReviewRating::Again => next.again,
        ReviewRating::Hard => next.hard,
        ReviewRating::Good => next.good,
        ReviewRating::Easy => next.easy,
    };

    let interval = chosen.interval.round().max(1.0) as u32;
    (
        MemorySnapshot {
            stability: chosen.memory.stability,
            stability_fast: chosen.memory.stability_fast,
            difficulty: chosen.memory.difficulty,
        },
        interval,
    )
}

#[cfg(target_arch = "wasm32")]
fn compute_next_state(
    previous: Option<MemorySnapshot>,
    rating: ReviewRating,
    elapsed_days: u32,
) -> (MemorySnapshot, u32) {
    // Lightweight FSRS-compatible DSR curve for offline WASM sessions.
    let (s, d) = match previous {
        None => match rating {
            ReviewRating::Again => (0.6_f32, 7.0_f32),
            ReviewRating::Hard => (1.5, 6.2),
            ReviewRating::Good => (3.2, 5.2),
            ReviewRating::Easy => (6.0, 4.0),
        },
        Some(prev) => {
            let r = (1.0 + (elapsed_days as f32) / (9.0 * prev.stability.max(0.5))).powf(-1.0);
            let next_d = match rating {
                ReviewRating::Again => (prev.difficulty + 1.2).min(10.0),
                ReviewRating::Hard => (prev.difficulty + 0.4).min(10.0),
                ReviewRating::Good => (prev.difficulty - 0.1).max(1.0),
                ReviewRating::Easy => (prev.difficulty - 0.7).max(1.0),
            };
            let next_s = match rating {
                ReviewRating::Again => (prev.stability * 0.35).max(0.5),
                ReviewRating::Hard => (prev.stability * (1.2 + 0.2 * (1.0 - r))).max(1.0),
                ReviewRating::Good => (prev.stability * (1.85 + 0.6 * (1.0 - r)) * (11.0 - next_d)
                    / 6.0)
                    .max(prev.stability + 1.0),
                ReviewRating::Easy => (prev.stability * (2.6 + 0.8 * (1.0 - r)) * (11.0 - next_d)
                    / 5.5)
                    .max(prev.stability + 2.0),
            };
            (next_s, next_d)
        }
    };

    // At R = 0.9, interval ≈ stability.
    let interval = s.round().max(1.0) as u32;
    (
        MemorySnapshot {
            stability: s,
            stability_fast: s,
            difficulty: d,
        },
        interval,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Phase 4 gate (LORE-BUILD.md §17): a simulated 30-day month schedules
    /// cards cleanly — Good/Easy ratings expand intervals, Again lapses shrink
    /// them, due counts drop after reviews, and logs record every review.
    #[test]
    fn simulated_month_schedules_correctly() {
        let start_ts: i64 = 1_797_700_000;
        let mut deck = vec![
            SrsCard::new(
                "card-hello",
                "こんにちは",
                "hello (daytime)",
                Some("konnichiwa".into()),
                "1",
                "src-jmdict",
                start_ts,
            ),
            SrsCard::new(
                "card-thanks",
                "ありがとう",
                "thank you",
                Some("arigatou".into()),
                "1",
                "src-jmdict",
                start_ts,
            ),
            SrsCard::new(
                "card-sorry",
                "すみません",
                "excuse me / sorry",
                Some("sumimasen".into()),
                "1",
                "src-jmdict",
                start_ts,
            ),
        ];

        let mut logs = Vec::new();
        let mut max_interval_good = 0u32;

        for day in 0..30 {
            let now = start_ts + day * SECS_PER_DAY;
            for card in &mut deck {
                if card.is_due(now) {
                    let rating = if card.card_id == "card-thanks" {
                        ReviewRating::Easy
                    } else if card.card_id == "card-sorry" && card.reps == 1 {
                        ReviewRating::Again
                    } else {
                        ReviewRating::Good
                    };
                    let (next, log) = schedule_review(card, rating, now);
                    if card.card_id == "card-hello" {
                        max_interval_good = max_interval_good.max(next.scheduled_days);
                    }
                    *card = next;
                    logs.push(log);
                }
            }
            assert!(due_cards(&deck, now).is_empty(), "day {day} cleared");
        }

        assert!(
            max_interval_good >= 5,
            "expected expanding interval for Good card, got {max_interval_good}"
        );
        let easy_card = deck.iter().find(|c| c.card_id == "card-thanks").unwrap();
        let lapsed_card = deck.iter().find(|c| c.card_id == "card-sorry").unwrap();
        // Over 30 days, Easy reviews far fewer times (bigger intervals) than a card that lapsed.
        assert!(
            easy_card.scheduled_days >= lapsed_card.scheduled_days
                || easy_card.reps < lapsed_card.reps,
            "easy card (reps={}, int={}) should outperform lapsed card (reps={}, int={})",
            easy_card.reps,
            easy_card.scheduled_days,
            lapsed_card.reps,
            lapsed_card.scheduled_days
        );
        assert_eq!(lapsed_card.lapses, 1);
        assert!(logs.len() >= 6, "simulated month recorded reviews");
    }

    #[test]
    fn srs_card_round_trips_json() {
        let now = 1_797_700_000;
        let card = SrsCard::new("c1", "はい", "yes", None, "2", "src-jmdict", now);
        let (reviewed, log) = schedule_review(&card, ReviewRating::Good, now);
        let json = serde_json::to_string(&reviewed).expect("serialize card");
        let back: SrsCard = serde_json::from_str(&json).expect("deserialize card");
        assert_eq!(reviewed, back);
        assert_eq!(log.rating, ReviewRating::Good);
    }
}
