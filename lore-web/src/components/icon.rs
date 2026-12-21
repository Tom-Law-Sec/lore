//! Icon primitive (plan §4.1, Q5): Lucide icons via `leptos_icons` + `icondata`.
//!
//! Chrome icons use Lucide. Custom inline SVG is reserved for Pip, the
//! BottomTabBar Pip-head, and the Path treasure chest — Lucide has no filled
//! chest equivalent (`LuChest` does not exist in icondata_lu).
//!
//! Verified name mapping (icondata_lu-0.1.0): flame→`LuFlame`, gem→`LuGem`,
//! bolt→`LuZap`, check→`LuCheck`, star→`LuStar`, lock→`LuLock`,
//! trophy→`LuTrophy`, house→`LuHouse` (not `LuHome`), signpost→`LuSignpost`,
//! book→`LuBookOpen`, video→`LuVideo`, app→`LuLayoutGrid`, close→`LuX`.
//!
//! Icons render at `1em` and inherit `currentColor`, so size them with
//! `font-size` and colour them with `color` in CSS (no width/height props).

pub use leptos_icons::Icon;
