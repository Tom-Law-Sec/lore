//! Pages (routes). Phase 2 (plan §6): `/` renders the main app (Path entry),
//! `/gallery` the component gallery (dev only), `/lesson/:lesson_id` the lesson
//! player. The gallery was the Phase 1 dev landing page; it moves to `/gallery`
//! so the landing route follows the reference screens.

pub mod ai_settings;
pub mod gallery;
pub mod labs;
pub mod lesson;
pub mod onboarding;
pub mod path;
pub mod practice;
pub mod setup_guides;
pub mod storage_settings;
pub mod study_views;
pub mod tabs;
pub mod video_view;

pub use ai_settings::AiSettingsPage;
pub use gallery::Gallery;
pub use labs::LabsPage;
pub use lesson::LessonPlayer;
pub use onboarding::{NewCoursePage, YourKitPage};
pub use path::PathEntry;
pub use storage_settings::StorageSettingsPage;
pub use study_views::{AudioRecapView, CheatSheetView, FlashcardsView, MindMapView};
pub use tabs::{LibraryPage, MePage, PipTutorPage, StudyPage};
pub use video_view::VideoClipsView;
