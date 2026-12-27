//! Smooth Windows build: desktop widgets. Their settings and the small pieces
//! of logic that can be tested without Windows: where each widget sits, the
//! calendar grid, and when the bar steps aside.
use crate::date::Date;
use serde::{Deserialize, Serialize};

/// The eight desktop widgets, in the order the settings list them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WidgetKind {
    Clock,
    Weather,
    Calendar,
    Notes,
    Pc,
    Music,
    Shortcuts,
    Photo,
}
impl WidgetKind {
    pub const ALL: &'static [WidgetKind] = &[
        WidgetKind::Clock,
        WidgetKind::Weather,
        WidgetKind::Calendar,
        WidgetKind::Notes,
        WidgetKind::Pc,
        WidgetKind::Music,
        WidgetKind::Shortcuts,
        WidgetKind::Photo,
    ];
    /// Stable name, as stored in the config file.
    pub fn key(self) -> &'static str {
        match self {
            WidgetKind::Clock => "clock",
            WidgetKind::Weather => "weather",
            WidgetKind::Calendar => "calendar",
            WidgetKind::Notes => "notes",
            WidgetKind::Pc => "pc",
            WidgetKind::Music => "music",
            WidgetKind::Shortcuts => "shortcuts",
            WidgetKind::Photo => "photo",
        }
    }
}

/// One widget: shown or not, and where. Coordinates are desktop pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetCfg {
    pub enabled: bool,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl WidgetCfg {
    pub const MIN_W: i32 = 150;
    pub const MIN_H: i32 = 90;
    pub const MAX_W: i32 = 900;
    pub const MAX_H: i32 = 900;
    fn at(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { enabled: true, x, y, w, h }
    }
    pub fn repair(&mut self) {
        self.w = self.w.clamp(Self::MIN_W, Self::MAX_W);
        self.h = self.h.clamp(Self::MIN_H, Self::MAX_H);
        // A position far off every screen is a typo, not a place.
        self.x = self.x.clamp(-4000, 16000);
        self.y = self.y.clamp(-4000, 16000);
    }
}
impl Default for WidgetCfg {
    fn default() -> Self {
        Self::at(24, 24, 260, 150)
    }
}

/// All the desktop widgets and what they show.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Widgets {
    /// Widgets cannot be dragged or resized while this is on.
    pub locked: bool,
    /// How solid the glass is, 0.35 (clear) to 1 (solid).
    pub opacity: f32,
    pub clock: WidgetCfg,
    pub weather: WidgetCfg,
    pub calendar: WidgetCfg,
    pub notes: WidgetCfg,
    pub pc: WidgetCfg,
    pub music: WidgetCfg,
    pub shortcuts: WidgetCfg,
    pub photo: WidgetCfg,
    /// The notes widget's text. Kept here, never sent anywhere.
    pub note_text: String,
    /// Apps and folders the shortcuts widget opens, as paths.
    pub shortcut_paths: Vec<String>,
    /// The picture the photo widget shows, as a path. Empty: none yet.
    pub photo_path: String,
}
impl Default for Widgets {
    fn default() -> Self {
        // A first arrangement down the left of the screen, then a second
        // column, so nothing starts on top of anything else.
        Self {
            locked: false,
            opacity: 0.88,
            clock: WidgetCfg::at(24, 24, 260, 130),
            weather: WidgetCfg::at(24, 170, 260, 150),
            calendar: WidgetCfg::at(24, 336, 260, 250),
            notes: WidgetCfg::at(300, 24, 280, 190),
            pc: WidgetCfg::at(300, 230, 280, 190),
            music: WidgetCfg::at(300, 436, 280, 150),
            shortcuts: WidgetCfg::at(596, 24, 260, 190),
            photo: WidgetCfg::at(596, 230, 260, 190),
            note_text: String::new(),
            shortcut_paths: vec![],
            photo_path: String::new(),
        }
    }
}
impl Widgets {
    pub fn get(&self, kind: WidgetKind) -> &WidgetCfg {
        match kind {
            WidgetKind::Clock => &self.clock,
            WidgetKind::Weather => &self.weather,
            WidgetKind::Calendar => &self.calendar,
            WidgetKind::Notes => &self.notes,
            WidgetKind::Pc => &self.pc,
            WidgetKind::Music => &self.music,
            WidgetKind::Shortcuts => &self.shortcuts,
            WidgetKind::Photo => &self.photo,
        }
    }
    pub fn get_mut(&mut self, kind: WidgetKind) -> &mut WidgetCfg {
        match kind {
            WidgetKind::Clock => &mut self.clock,
            WidgetKind::Weather => &mut self.weather,
            WidgetKind::Calendar => &mut self.calendar,
            WidgetKind::Notes => &mut self.notes,
            WidgetKind::Pc => &mut self.pc,
            WidgetKind::Music => &mut self.music,
            WidgetKind::Shortcuts => &mut self.shortcuts,
            WidgetKind::Photo => &mut self.photo,
        }
    }
    pub fn any_enabled(&self) -> bool {
        WidgetKind::ALL.iter().any(|k| self.get(*k).enabled)
    }
    pub fn repair(&mut self) {
        self.opacity = if self.opacity.is_finite() { self.opacity.clamp(0.35, 1.0) } else { 0.88 };
        for kind in WidgetKind::ALL {
            self.get_mut(*kind).repair();
        }
        self.shortcut_paths.retain(|p| !p.trim().is_empty());
        self.shortcut_paths.truncate(24);
        // Notes are a sticky note, not a document.
        if self.note_text.chars().count() > 4000 {
            self.note_text = self.note_text.chars().take(4000).collect();
        }
    }
}


/// A widget position that can actually be seen: unchanged while any part of
/// it lies inside `view` (left, top, right, bottom of the virtual screen),
/// otherwise the `fallback` spot. Guards against a saved position on a
/// monitor that is no longer there.
pub fn bring_into_view(x: i32, y: i32, w: i32, h: i32, view: (i32, i32, i32, i32), fallback: (i32, i32)) -> (i32, i32) {
    let (l, t, r, b) = view;
    if x + w > l && x < r && y + h > t && y < b {
        (x, y)
    } else {
        fallback
    }
}

/// Whether the bar leaves: hidden by hand, covered by something full screen
/// (only while that setting is on), set to always hide, or reached by a
/// window. The manual state is separate, so the end of a full-screen video
/// never brings back a bar that was hidden by hand.
pub fn bar_away(manual: bool, fullscreen: bool, hide_fullscreen: bool, hide_always: bool, reached: bool) -> bool {
    manual || (fullscreen && hide_fullscreen) || hide_always || reached
}

/// The 42 cells of a month view: blanks, then the days. Weeks start on
/// Monday unless told otherwise.
pub fn month_cells(year: i32, month: u8, monday_first: bool) -> Vec<Option<u8>> {
    let first = Date::new(year, month, 1);
    let lead = if monday_first { first.weekday() } else { (first.weekday() + 1) % 7 };
    let mut cells: Vec<Option<u8>> = vec![None; lead];
    cells.extend((1..=first.month_len()).map(Some));
    cells.resize(42, None);
    cells
}

/// `1.5 GB`, `300 MB`, `12 KB`: sizes for the PC widget.
pub fn bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 || v >= 100.0 {
        format!("{v:.0} {}", UNITS[u])
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

/// A share of a whole as a whole percent, 0–100.
pub fn percent(part: u64, whole: u64) -> u32 {
    if whole == 0 {
        0
    } else {
        ((part as f64 / whole as f64) * 100.0).round().clamp(0.0, 100.0) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    
    #[test]
    fn lost_widgets_come_back_into_view() {
        let view = (0, 0, 1920, 1080);
        assert_eq!(bring_into_view(24, 24, 260, 130, view, (24, 24)), (24, 24));
        // Partly off the edge is still reachable.
        assert_eq!(bring_into_view(-200, 1000, 260, 130, view, (24, 24)), (-200, 1000));
        // Fully on a monitor that is gone: back to the fallback spot.
        assert_eq!(bring_into_view(4000, 300, 260, 130, view, (24, 24)), (24, 24));
        assert_eq!(bring_into_view(100, -900, 260, 130, view, (316, 24)), (316, 24));
    }

    fn defaults_are_shown_apart_and_repair_clamps() {
        let mut w = Widgets::default();
        assert!(w.any_enabled() && !w.locked);
        let places: Vec<(i32, i32)> = WidgetKind::ALL.iter().map(|k| (w.get(*k).x, w.get(*k).y)).collect();
        let mut sorted = places.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(places.len(), sorted.len());
        w.opacity = 9.0;
        w.clock.w = 10;
        w.clock.x = 999_999;
        w.shortcut_paths = vec!["".into(), "  ".into(), "C:\\x".into()];
        w.repair();
        assert_eq!(w.opacity, 1.0);
        assert_eq!(w.clock.w, WidgetCfg::MIN_W);
        assert_eq!(w.clock.x, 16000);
        assert_eq!(w.shortcut_paths, ["C:\\x"]);
        w.opacity = f32::NAN;
        w.repair();
        assert_eq!(w.opacity, 0.88);
    }
    #[test]
    fn manual_hide_survives_the_end_of_full_screen() {
        // Hidden by hand: away whatever full screen does.
        assert!(bar_away(true, true, true, false, false));
        assert!(bar_away(true, false, true, false, false));
        // Full screen hides only while the setting is on.
        assert!(bar_away(false, true, true, false, false));
        assert!(!bar_away(false, true, false, false, false));
        // Nothing in the way: the bar stays.
        assert!(!bar_away(false, false, true, false, false));
        assert!(bar_away(false, false, true, true, false));
        assert!(bar_away(false, false, true, false, true));
    }
    #[test]
    fn month_grid() {
        // December 2026 starts on a Tuesday.
        let cells = month_cells(2026, 12, true);
        assert_eq!(cells.len(), 42);
        assert_eq!(&cells[..4], &[None, Some(1), Some(2), Some(3)]);
        assert_eq!(cells.iter().flatten().count(), 31);
        let sunday = month_cells(2026, 12, false);
        assert_eq!(&sunday[..4], &[None, None, Some(1), Some(2)]);
        // February of a leap year.
        assert_eq!(month_cells(2028, 2, true).iter().flatten().count(), 29);
    }
    #[test]
    fn sizes_and_percents() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1536), "1.5 KB");
        assert_eq!(bytes(300 * 1024 * 1024), "300 MB");
        assert_eq!(bytes(2 * 1024 * 1024 * 1024), "2.0 GB");
        assert_eq!((percent(1, 4), percent(5, 4), percent(1, 0)), (25, 100, 0));
    }
}
