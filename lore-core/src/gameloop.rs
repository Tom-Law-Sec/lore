//! Game loop state, `Europe/London` day-boundary streak logic, daily quests,
//! chests, and mastery helpers (LORE-BUILD.md §15, §17 Phase 3 gate).
//!
//! Pure, deterministic, zero-dependency Rust so it compiles cleanly for both
//! native and `wasm32-unknown-unknown` without pulling heavy timezone tables.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// Civil calendar date `(year, month, day)`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LocalDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl LocalDate {
    /// Format as `YYYY-MM-DD`.
    pub fn to_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Parse `YYYY-MM-DD`.
    pub fn from_iso(s: &str) -> Option<Self> {
        let mut parts = s.split('-');
        let year = parts.next()?.parse().ok()?;
        let month = parts.next()?.parse().ok()?;
        let day = parts.next()?.parse().ok()?;
        if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// Days since Unix epoch (1970-01-01), Howard Hinnant's civil-to-days algorithm.
    pub fn to_epoch_days(self) -> i64 {
        let y = self.year as i64 - if self.month <= 2 { 1 } else { 0 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let m = self.month as i64;
        let d = self.day as i64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// Convert days since Unix epoch back to civil date (Howard Hinnant's algorithm).
    pub fn from_epoch_days(z: i64) -> Self {
        let z = z + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
        Self {
            year,
            month: m as u32,
            day: d as u32,
        }
    }
}

/// Day of week for a UTC epoch day: `0 = Sunday .. 6 = Saturday`.
fn weekday_from_epoch_days(days: i64) -> i64 {
    // 1970-01-01 was a Thursday (4).
    (days + 4).rem_euclid(7)
}

/// Last Sunday of a given `(year, month)` as epoch days.
fn last_sunday_epoch_days(year: i32, month: u32) -> i64 {
    let last_day = match month {
        3 => 31,
        10 => 31,
        _ => 30,
    };
    let d = LocalDate {
        year,
        month,
        day: last_day,
    }
    .to_epoch_days();
    d - weekday_from_epoch_days(d)
}

/// `true` when `utc_secs` falls inside British Summer Time (UTC+1).
/// Rule (post-1996 EU/UK): BST starts on the last Sunday of March at 01:00 UTC
/// and ends on the last Sunday of October at 01:00 UTC.
pub fn is_london_bst(utc_secs: i64) -> bool {
    let utc_days = utc_secs.div_euclid(86_400);
    let year = LocalDate::from_epoch_days(utc_days).year;
    let start = last_sunday_epoch_days(year, 3) * 86_400 + 3600;
    let end = last_sunday_epoch_days(year, 10) * 86_400 + 3600;
    utc_secs >= start && utc_secs < end
}

/// Convert a UTC Unix timestamp (seconds) to the local calendar date in `Europe/London`.
pub fn london_date(utc_secs: i64) -> LocalDate {
    let offset = if is_london_bst(utc_secs) { 3600 } else { 0 };
    let local_days = (utc_secs + offset).div_euclid(86_400);
    LocalDate::from_epoch_days(local_days)
}

/// Study cadence selected during course onboarding.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StudyCadence {
    Daily,
    Weekly,
}

/// Flexible per-course study schedule supporting short daily sessions OR longer
/// weekly deep-dive sessions (theory + hands-on practical lab split).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CourseSchedule {
    pub cadence: StudyCadence,
    pub sessions_per_week: u8,
    pub days: Vec<String>,
    pub session_minutes: u32,
    pub theory_minutes: u32,
    pub practical_minutes: u32,
}

impl CourseSchedule {
    /// Build a schedule and split each session into theory + practical minutes.
    /// Practical-heavy courses (coding, cyber, CAD, crafts) split 60/40; others 80/20.
    pub fn new(
        cadence: StudyCadence,
        sessions_per_week: u8,
        days: Vec<String>,
        session_minutes: u32,
        practical_heavy: bool,
    ) -> Self {
        let clamped = session_minutes.max(5);
        let theory = if practical_heavy {
            ((clamped as f32) * 0.6).round() as u32
        } else {
            ((clamped as f32) * 0.8).round() as u32
        };
        let practical = clamped.saturating_sub(theory);
        let spw = match cadence {
            StudyCadence::Daily => 7,
            StudyCadence::Weekly => sessions_per_week.clamp(1, 7),
        };
        Self {
            cadence,
            sessions_per_week: spw,
            days,
            session_minutes: clamped,
            theory_minutes: theory,
            practical_minutes: practical,
        }
    }

    /// Compact summary label for onboarding & Path previews.
    pub fn summary_label(&self) -> String {
        let freq = match self.cadence {
            StudyCadence::Daily => "Daily".to_string(),
            StudyCadence::Weekly => {
                if self.days.is_empty() {
                    format!("{}×/week", self.sessions_per_week)
                } else {
                    format!(
                        "{}×/week ({})",
                        self.sessions_per_week,
                        self.days.join(", ")
                    )
                }
            }
        };
        if self.practical_minutes > 0 {
            format!(
                "{freq} · {} min → {} min theory + {} min practical lab",
                self.session_minutes, self.theory_minutes, self.practical_minutes
            )
        } else {
            format!("{freq} · {} min", self.session_minutes)
        }
    }
}

/// Participation status recorded by a learner's study check-in.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CheckInStatus {
    Completed,
    Partial,
    Rescheduled,
}

/// One persisted study-session participation check-in.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CheckInEntry {
    pub day: String,
    pub course_id: String,
    pub status: CheckInStatus,
    pub minutes: u32,
    pub note: String,
}

/// One of the 3 daily quests (§15).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DailyQuest {
    pub id: String,
    pub title: String,
    pub progress: u32,
    pub target: u32,
    pub reward_gems: u32,
    pub claimed: bool,
}

impl DailyQuest {
    pub fn is_complete(&self) -> bool {
        self.progress >= self.target
    }
}

/// Persistent learner game state (§15). Stored in `localStorage` in Phase 3
/// and backed by SQLite API in Phase 4+.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub xp: u32,
    pub gems: u32,
    pub streak: u32,
    pub streak_freezes: u32,
    /// Last practice date in `Europe/London` (`YYYY-MM-DD`).
    pub last_practice_day: Option<String>,
    /// Current `Europe/London` day for daily XP & quests (`YYYY-MM-DD`).
    pub active_day: Option<String>,
    pub daily_xp: u32,
    pub daily_goal_xp: u32,
    pub daily_lessons: u32,
    /// Optional energy system (off by default per LORE-BUILD.md §15).
    pub energy_enabled: bool,
    pub energy: u32,
    /// Completed lesson IDs (e.g. `"1.1"`, `"1.2"`).
    pub completed_lessons: BTreeSet<String>,
    /// Last checked answer per exercise (Unix milliseconds, correct). No answer text.
    #[serde(default)]
    pub exercise_reviews: BTreeMap<String, (i64, bool)>,
    /// False entries propagate removals to offline devices.
    #[serde(default)]
    pub saved_sections: BTreeMap<String, (i64, bool)>,
    /// Claimed chest IDs (e.g. `"chest-1"`).
    pub claimed_chests: BTreeSet<String>,
    /// Daily quests for `active_day`.
    pub daily_quests: Vec<DailyQuest>,
    /// Practice day history (`YYYY-MM-DD` in `Europe/London`) for the Me calendar.
    pub practice_days: BTreeSet<String>,
    /// Learner session check-ins (participation & retention tracking).
    #[serde(default)]
    pub check_ins: Vec<CheckInEntry>,
    /// Most recent `Europe/London` day where a Streak Save (`⚡`) automatically protected the streak.
    #[serde(default)]
    pub last_save_used_day: Option<String>,
}

impl Default for GameState {
    fn default() -> Self {
        Self {
            xp: 0,
            gems: 0,
            streak: 0,
            streak_freezes: 1,
            last_practice_day: None,
            active_day: None,
            daily_xp: 0,
            daily_goal_xp: 30,
            daily_lessons: 0,
            energy_enabled: false,
            energy: 5,
            completed_lessons: BTreeSet::new(),
            exercise_reviews: BTreeMap::new(),
            saved_sections: BTreeMap::new(),
            claimed_chests: BTreeSet::new(),
            daily_quests: default_quests(),
            practice_days: BTreeSet::new(),
            check_ins: Vec::new(),
            last_save_used_day: None,
        }
    }
}

pub fn default_quests() -> Vec<DailyQuest> {
    vec![
        DailyQuest {
            id: "q-xp".into(),
            title: "Earn 30 XP".into(),
            progress: 0,
            target: 30,
            reward_gems: 15,
            claimed: false,
        },
        DailyQuest {
            id: "q-lesson".into(),
            title: "Complete 1 lesson".into(),
            progress: 0,
            target: 1,
            reward_gems: 10,
            claimed: false,
        },
        DailyQuest {
            id: "q-perfect".into(),
            title: "Score 80%+ accuracy".into(),
            progress: 0,
            target: 1,
            reward_gems: 20,
            claimed: false,
        },
    ]
}

impl GameState {
    /// Reset daily counters/quests if `utc_secs` is on a new `Europe/London` day.
    pub fn rollover_day(&mut self, utc_secs: i64) {
        let today = london_date(utc_secs).to_iso();
        if self.active_day.as_deref() != Some(today.as_str()) {
            self.active_day = Some(today);
            self.daily_xp = 0;
            self.daily_lessons = 0;
            self.daily_quests = default_quests();
        }
    }

    /// Enforce 24-hour streak protection on app launch using lightning Streak Saves (`streak_freezes`).
    /// When a day is missed, automatically consumes 1 Streak Save per missed day and moves
    /// `last_practice_day` to yesterday so today's lesson increments the streak without double-charging.
    pub fn enforce_streak_saves(&mut self, utc_secs: i64) -> Option<String> {
        let today = london_date(utc_secs);
        let today_iso = today.to_iso();
        if self.streak == 0 {
            return None;
        }
        let prev = self
            .last_practice_day
            .as_deref()
            .and_then(LocalDate::from_iso)?;
        let diff = today.to_epoch_days() - prev.to_epoch_days();
        if diff < 2 {
            return None;
        }
        let missed = (diff - 1) as u32;
        if self.streak_freezes >= missed {
            self.streak_freezes -= missed;
            let yesterday = LocalDate::from_epoch_days(today.to_epoch_days() - 1).to_iso();
            self.last_practice_day = Some(yesterday);
            self.last_save_used_day = Some(today_iso);
            Some(format!(
                "Streak Save protected your {}-day streak! ({} left)",
                self.streak, self.streak_freezes
            ))
        } else {
            self.streak_freezes = 0;
            self.streak = 0;
            Some("Streak reset after missing over 24 hours with no Streak Saves left.".into())
        }
    }

    /// Claim a unit treasure chest once, awarding +1 Streak Save (capped at 5).
    pub fn claim_streak_save_chest(&mut self, chest_id: &str) -> bool {
        if self.claimed_chests.insert(chest_id.to_string()) {
            self.streak_freezes = (self.streak_freezes + 1).min(5);
            true
        } else {
            false
        }
    }

    /// Award +1 Streak Save whenever the learner hits a 3-day streak milestone (capped at 5).
    pub fn award_streak_save_milestone(&mut self) {
        if self.streak > 0 && self.streak.is_multiple_of(3) && self.streak_freezes < 5 {
            self.streak_freezes += 1;
        }
    }

    /// Record a study-schedule participation check-in. `Completed` and `Partial`
    /// credit practice participation for the day and keep the streak alive.
    pub fn record_check_in(
        &mut self,
        course_id: &str,
        status: CheckInStatus,
        minutes: u32,
        note: String,
        now_utc_secs: i64,
    ) {
        self.rollover_day(now_utc_secs);
        let day = london_date(now_utc_secs).to_iso();
        self.check_ins.push(CheckInEntry {
            day: day.clone(),
            course_id: course_id.to_string(),
            status,
            minutes,
            note: note.trim().to_string(),
        });
        if matches!(status, CheckInStatus::Completed | CheckInStatus::Partial) {
            if self.last_practice_day.as_deref() != Some(day.as_str()) {
                if let Some(prev_iso) = &self.last_practice_day {
                    if let (Some(prev), Some(curr)) =
                        (LocalDate::from_iso(prev_iso), LocalDate::from_iso(&day))
                    {
                        let gap = curr.to_epoch_days() - prev.to_epoch_days();
                        if gap == 1 {
                            self.streak += 1;
                        } else if gap > 1 && self.streak_freezes > 0 {
                            self.streak_freezes -= 1;
                        } else if gap > 1 {
                            self.streak = 1;
                        }
                    } else {
                        self.streak = 1;
                    }
                } else {
                    self.streak = 1;
                }
                self.last_practice_day = Some(day.clone());
            }
            self.practice_days.insert(day);
        }
    }

    /// Record a completed lesson, updating streak (in `Europe/London`), XP,
    /// daily quests, and practice history.
    pub fn record_lesson_completion(
        &mut self,
        lesson_id: &str,
        xp_earned: u32,
        accuracy_pct: u32,
        utc_secs: i64,
    ) {
        self.rollover_day(utc_secs);
        let today = london_date(utc_secs);
        let today_iso = today.to_iso();

        match self
            .last_practice_day
            .as_deref()
            .and_then(LocalDate::from_iso)
        {
            None => {
                self.streak = 1;
            }
            Some(prev) => {
                let diff = today.to_epoch_days() - prev.to_epoch_days();
                if diff <= 0 {
                    // Same Europe/London day (or clock skew) — streak stays as is.
                    if self.streak == 0 {
                        self.streak = 1;
                    }
                } else if diff == 1 {
                    self.streak += 1;
                    self.award_streak_save_milestone();
                } else if diff == 2 && self.streak_freezes > 0 {
                    // One missed day saved by a streak freeze.
                    self.streak_freezes -= 1;
                } else {
                    self.streak = 1;
                }
            }
        }

        self.last_practice_day = Some(today_iso.clone());
        self.practice_days.insert(today_iso);
        self.xp += xp_earned;
        self.daily_xp += xp_earned;
        self.daily_lessons += 1;
        self.completed_lessons.insert(lesson_id.to_string());

        for q in &mut self.daily_quests {
            match q.id.as_str() {
                "q-xp" => q.progress = (q.progress + xp_earned).min(q.target),
                "q-lesson" => q.progress = (q.progress + 1).min(q.target),
                "q-perfect" if accuracy_pct >= 80 => q.progress = q.target,
                _ => {}
            }
        }
    }

    /// Claim a completed daily quest reward (returns gems awarded, 0 if ineligible).
    pub fn claim_quest(&mut self, quest_id: &str) -> u32 {
        if let Some(q) = self.daily_quests.iter_mut().find(|q| q.id == quest_id)
            && q.is_complete()
            && !q.claimed
        {
            q.claimed = true;
            self.gems += q.reward_gems;
            return q.reward_gems;
        }
        0
    }

    /// Claim a path treasure chest (once). Returns gems awarded.
    pub fn claim_chest(&mut self, chest_id: &str, gems_reward: u32) -> u32 {
        if self.claimed_chests.insert(chest_id.to_string()) {
            self.gems += gems_reward;
            gems_reward
        } else {
            0
        }
    }

    /// `true` if the lesson is unlocked (first lesson of unit 1, or previous
    /// lesson in flattened course order is completed).
    pub fn is_lesson_unlocked(&self, lesson_id: &str, ordered_ids: &[String]) -> bool {
        if self.completed_lessons.contains(lesson_id) {
            return true;
        }
        match ordered_ids.iter().position(|id| id == lesson_id) {
            Some(0) => true,
            Some(idx) => self.completed_lessons.contains(&ordered_ids[idx - 1]),
            None => false,
        }
    }

    /// Returns the first uncompleted lesson id in order (the current active node).
    pub fn current_lesson_id<'a>(&self, ordered_ids: &'a [String]) -> Option<&'a str> {
        ordered_ids
            .iter()
            .find(|id| !self.completed_lessons.contains(id.as_str()))
            .or_else(|| ordered_ids.last())
            .map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(year: i32, month: u32, day: u32, hour: u32, min: u32) -> i64 {
        let days = LocalDate { year, month, day }.to_epoch_days();
        days * 86_400 + (hour as i64) * 3600 + (min as i64) * 60
    }

    #[test]
    fn london_dst_winter_and_summer() {
        // Winter (GMT = UTC+0): 23:30 UTC on Jan 10 is still Jan 10 in London.
        assert_eq!(london_date(utc(2026, 1, 10, 23, 30)).to_iso(), "2026-01-10");
        assert_eq!(london_date(utc(2026, 1, 11, 0, 10)).to_iso(), "2026-01-11");

        // Summer (BST = UTC+1): 23:30 UTC on Jul 10 is 00:30 BST on Jul 11 in London!
        assert!(is_london_bst(utc(2026, 7, 10, 23, 30)));
        assert_eq!(london_date(utc(2026, 7, 10, 23, 30)).to_iso(), "2026-07-11");
    }

    #[test]
    fn london_dst_spring_forward_and_fall_back() {
        // 2026 last Sunday of March is 2026-03-29 (BST starts 01:00 UTC).
        assert!(!is_london_bst(utc(2026, 3, 29, 0, 59)));
        assert!(is_london_bst(utc(2026, 3, 29, 1, 0)));

        // 2026 last Sunday of October is 2026-10-25 (BST ends 01:00 UTC).
        assert!(is_london_bst(utc(2026, 10, 25, 0, 59)));
        assert!(!is_london_bst(utc(2026, 10, 25, 1, 0)));
    }

    #[test]
    fn streak_survives_london_bst_day_boundary() {
        let mut s = GameState::default();
        // Lesson 1 at 22:45 UTC on Jul 10 (23:45 BST Jul 10).
        s.record_lesson_completion("1.1", 50, 100, utc(2026, 7, 10, 22, 45));
        assert_eq!(s.streak, 1);
        assert_eq!(s.last_practice_day.as_deref(), Some("2026-07-10"));

        // Lesson 2 at 23:15 UTC on Jul 10 (00:15 BST Jul 11) — next day in London!
        s.record_lesson_completion("1.2", 40, 80, utc(2026, 7, 10, 23, 15));
        assert_eq!(s.streak, 2);
        assert_eq!(s.last_practice_day.as_deref(), Some("2026-07-11"));

        // Lesson 3 later same London day — does not double-increment.
        s.record_lesson_completion("1.3", 30, 100, utc(2026, 7, 11, 12, 0));
        assert_eq!(s.streak, 2);
        assert_eq!(s.xp, 120);
    }

    #[test]
    fn streak_freeze_saves_one_missed_day_then_resets() {
        let mut s = GameState {
            streak_freezes: 1,
            ..Default::default()
        };
        s.record_lesson_completion("1.1", 50, 100, utc(2026, 12, 1, 18, 0));
        s.record_lesson_completion("1.2", 50, 100, utc(2026, 12, 2, 18, 0));
        assert_eq!(s.streak, 2);

        // Skip Dec 3, practice Dec 4 → freeze consumed, streak survives!
        s.record_lesson_completion("1.3", 50, 100, utc(2026, 12, 4, 18, 0));
        assert_eq!(s.streak, 2);
        assert_eq!(s.streak_freezes, 0);

        // Skip Dec 5, practice Dec 6 with 0 freezes → resets to 1.
        s.record_lesson_completion("2.1", 50, 100, utc(2026, 12, 6, 18, 0));
        assert_eq!(s.streak, 1);
    }

    #[test]
    fn daily_quests_and_chests_award_gems_once() {
        let mut s = GameState::default();
        let initial_gems = s.gems;
        s.record_lesson_completion("1.1", 30, 90, utc(2026, 12, 19, 10, 0));
        assert_eq!(s.claim_quest("q-xp"), 15);
        assert_eq!(s.claim_quest("q-xp"), 0);
        assert_eq!(s.claim_quest("q-lesson"), 10);
        assert_eq!(s.claim_quest("q-perfect"), 20);
        assert_eq!(s.claim_chest("chest-1", 25), 25);
        assert_eq!(s.claim_chest("chest-1", 25), 0);
        assert_eq!(s.gems, initial_gems + 70);
    }

    #[test]
    fn lesson_unlock_progression() {
        let ordered = vec!["1.1".to_string(), "1.2".to_string(), "1.3".to_string()];
        let mut s = GameState::default();
        assert!(s.is_lesson_unlocked("1.1", &ordered));
        assert!(!s.is_lesson_unlocked("1.2", &ordered));
        assert_eq!(s.current_lesson_id(&ordered), Some("1.1"));

        s.record_lesson_completion("1.1", 50, 100, utc(2026, 12, 19, 10, 0));
        assert!(s.is_lesson_unlocked("1.2", &ordered));
        assert!(!s.is_lesson_unlocked("1.3", &ordered));
        assert_eq!(s.current_lesson_id(&ordered), Some("1.2"));
    }

    #[test]
    fn game_state_round_trips_json() {
        let mut s = GameState::default();
        s.record_lesson_completion("1.1", 50, 100, utc(2026, 12, 19, 10, 0));
        let json = serde_json::to_string(&s).expect("serialize");
        let back: GameState = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(s, back);
    }

    #[test]
    fn course_schedule_splits_theory_and_practical() {
        let practical = CourseSchedule::new(
            StudyCadence::Weekly,
            2,
            vec!["Tue".into(), "Thu".into()],
            120,
            true,
        );
        assert_eq!(practical.sessions_per_week, 2);
        assert_eq!(practical.theory_minutes, 72);
        assert_eq!(practical.practical_minutes, 48);
        assert!(practical.summary_label().contains("Tue, Thu"));

        let lang = CourseSchedule::new(StudyCadence::Daily, 7, vec![], 30, false);
        assert_eq!(lang.theory_minutes, 24);
        assert_eq!(lang.practical_minutes, 6);
    }

    #[test]
    fn check_in_records_participation_and_reschedule_does_not_mark_practice() {
        let mut s = GameState::default();
        s.record_check_in(
            "rust",
            CheckInStatus::Rescheduled,
            0,
            "Busy night".into(),
            utc(2026, 12, 19, 19, 0),
        );
        assert_eq!(s.check_ins.len(), 1);
        assert_eq!(s.streak, 0);

        s.record_check_in(
            "rust",
            CheckInStatus::Completed,
            90,
            "Finished ownership lab".into(),
            utc(2026, 12, 20, 19, 0),
        );
        assert_eq!(s.check_ins.len(), 2);
        assert_eq!(s.streak, 1);
    }

    #[test]
    fn enforce_streak_saves_protects_24h_miss_and_resets_when_empty() {
        let mut s = GameState::default();
        s.record_lesson_completion("1.1", 30, 100, utc(2026, 12, 10, 18, 0));
        assert_eq!(s.streak, 1);
        assert_eq!(s.streak_freezes, 1);

        // Miss Dec 11 -> open app on Dec 12: Streak Save consumed, streak preserved!
        let notice = s.enforce_streak_saves(utc(2026, 12, 12, 10, 0));
        assert!(notice.is_some());
        assert_eq!(s.streak, 1);
        assert_eq!(s.streak_freezes, 0);
        assert_eq!(s.last_practice_day.as_deref(), Some("2026-12-11"));

        // Completing today increments streak cleanly to 2 (no double-charge)
        s.record_lesson_completion("1.2", 30, 100, utc(2026, 12, 12, 12, 0));
        assert_eq!(s.streak, 2);

        // Miss Dec 13 with 0 saves -> resets streak on Dec 14
        let reset = s.enforce_streak_saves(utc(2026, 12, 14, 10, 0));
        assert!(reset.unwrap().contains("reset"));
        assert_eq!(s.streak, 0);

        // Unit chest awards +1 Streak Save once
        assert!(s.claim_streak_save_chest("chest-1"));
        assert_eq!(s.streak_freezes, 1);
        assert!(!s.claim_streak_save_chest("chest-1"));
        assert_eq!(s.streak_freezes, 1);
    }
}
