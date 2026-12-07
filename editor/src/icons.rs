//! Icons are Unicode glyphs baked into the default egui font, so the editor needs no
//! image assets to look consistent. Keeping them in one module makes it easy to swap in
//! a custom icon font later.

pub const BRAND: &str = "❀";
pub const CREATE: &str = "＋";
pub const DELETE: &str = "⌦";
pub const DUPLICATE: &str = "⧉";
pub const SAVE: &str = "💾";
pub const PLAY: &str = "▶";
pub const PAUSE: &str = "❚❚";
pub const STOP: &str = "■";
pub const GRID: &str = "⊞";
pub const FRAME: &str = "⌖";
pub const ORBIT: &str = "🛰";
pub const FLY: &str = "✈";
pub const SEARCH: &str = "🔍";
pub const REFRESH: &str = "⟳";
pub const MENU: &str = "☰";
pub const CONSOLE: &str = "▤";
pub const CLOSE: &str = "✕";

/// Tool glyphs (Select / Move / Rotate / Scale).
pub const TOOL_SELECT: &str = "⭘";
pub const TOOL_MOVE: &str = "✥";
pub const TOOL_ROTATE: &str = "↻";
pub const TOOL_SCALE: &str = "⤢";

/// Entity glyphs.
pub const MESH: &str = "◈";
pub const LIGHT: &str = "☀";
pub const CAMERA: &str = "▣";
pub const GROUP: &str = "▤";
pub const EMPTY: &str = "◇";
