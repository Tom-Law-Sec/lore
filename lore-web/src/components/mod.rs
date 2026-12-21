//! Lore UI primitives (Phase 1 task 3, plan §4.1) and app shell (task 4, §4.2).
//!
//! Styling lives in `styles/components.css` (primitives) and `styles/shell.css`
//! (shell chrome); design tokens in `styles/tokens.css`. These are the building
//! blocks for the shell (task 4) and Pip (task 5).

pub mod app_shell;
pub mod badge;
pub mod bottom_tab_bar;
pub mod button;
pub mod card;
pub mod checkbox;
pub mod chip;
pub mod diagram;
pub mod exercises;
pub mod icon;
pub mod notifications;
pub mod pip;
pub mod pip_drawer;
pub mod progress_bar;
pub mod text_input;
pub mod tile;
pub mod top_bar;

pub use app_shell::AppShell;
pub use badge::{Badge, BadgeTone};
pub use bottom_tab_bar::{BottomTabBar, Tab};
pub use button::{Button, ButtonVariant};
pub use card::Card;
pub use checkbox::Checkbox;
pub use chip::Chip;
pub use diagram::VisualDiagramView;
pub use icon::Icon;
pub use notifications::InAppNotificationBanner;
pub use pip::{Pip, PipCodeInspector, PipState, PipTrigger};
pub use pip_drawer::PipHelpDrawer;
pub use progress_bar::ProgressBar;
pub use text_input::TextInput;
pub use tile::{Tile, TileTone};
pub use top_bar::TopBar;
