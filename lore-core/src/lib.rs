//! Lore core: shared types, FSRS spaced repetition, and grading.
//!
//! Phase 2 adds the exercise model (LORE-BUILD.md §8): a Rust [`Exercise`] enum
//! with 6 variants, each with a serde JSON payload and a pure grader
//! ([`grade`]). The FSRS scheduler lands in Phase 4.

mod paging;
pub use paging::{is_language_course, pages};
mod ai;
mod course;
mod diagrams;
mod exercise;
mod gameloop;
mod inspectors;
mod kit;
mod srs;
mod storage;
mod study;
mod video;

pub use ai::{
    AiProviderKind, AiProviderPublicConfig, AiProviderSettings, GoalRefineRequest, GoalRefinement,
    PRACTICAL_AND_FILE_FORMATS_RULE, PRONUNCIATION_SYSTEM_RULE, TEACH_BEFORE_QUIZ_RULE,
    TUTOR_NO_CHEATING_AND_DIAGRAMS_RULE, VIDEO_SNIPPET_RULE, combined_ai_system_rules, mask_secret,
    refine_goal_locally, slugify_topic,
};
pub use course::{
    Course, CourseLibraryItem, Evidence, Lesson, PracticalFeedback, PracticalSubmission,
    PracticalTask, TeachCard, Unit, UnitStatus, build_custom_course, course, course_badge,
    is_japanese_course, japanese_romaji, pronunciation_for, reading_before_flip,
    starter_cards_for_course,
};
pub use diagrams::{
    DiagramKind, DiagramNode, DiagramStep, DynamicBar, DynamicGraphSpec, DynamicVector,
    GraphCurveKind, PipTutorReply, PipTutorRequest, VisualDiagram, build_pip_tutor_reply,
    generate_visual_diagram, is_answer_seeking_request, sanitize_diagram, should_attach_diagram,
};
pub use exercise::{Answer, Choice, Exercise, Prompt, grade, normalise};
pub use gameloop::{
    CheckInEntry, CheckInStatus, CourseSchedule, DailyQuest, GameState, LocalDate, StudyCadence,
    is_london_bst, london_date,
};
pub use inspectors::{
    FileInspectorSpec, SubmissionReview, detect_file_inspector, required_inspectors_for_topic,
    review_submission_locally, vetted_inspector_registry,
};
pub use kit::{
    DownloadAction, KitCategory, KitItem, Platform, RegistryStatus, has_affiliate_tag,
    kit_items_for_course, seed_kit_registry, verify_sha256, visible_download_action,
};
pub use srs::{
    DESIRED_RETENTION, MemorySnapshot, ReviewLogEntry, ReviewRating, SECS_PER_DAY, SrsCard,
    due_cards, schedule_review,
};
pub use storage::{CloudStorageKind, CloudStoragePublicConfig, CloudStorageSettings};
pub use study::{
    AudioRecap, CheatEntry, CheatSheet, Difficulty, GeneratedQuiz, MindMap, MindMapNode,
    RecapSegment, SourceCitation, SourcedQuestion, StudyRequestKind, TrustTier,
    cards_for_completed_lesson, generate_audio_recap, generate_cheat_sheet, generate_checkpoint,
    generate_flashcards, generate_mind_map, generate_quiz, lesson_topic_for_card,
    route_study_prompt, seed_sources,
};
pub use video::{VideoSnippet, seed_video_snippets};
