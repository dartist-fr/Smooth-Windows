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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetCfg {
    pub enabled: bool,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Own opacity 0.35..=1; `None` follows the global widget opacity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    /// Own tint as `#rrggbb`; empty follows the bar palette.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tint: String,
    /// Text size multiplier, 0.8..=1.4.
    #[serde(default = "one")]
    pub text_scale: f32,
}
fn one() -> f32 { 1.0 }
impl WidgetCfg {
    pub const MIN_W: i32 = 150;
    pub const MIN_H: i32 = 90;
    pub const MAX_W: i32 = 900;
    pub const MAX_H: i32 = 900;
    fn at(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { enabled: true, x, y, w, h, opacity: None, tint: String::new(), text_scale: 1.0 }
    }
    pub fn repair(&mut self) {
        self.w = self.w.clamp(Self::MIN_W, Self::MAX_W);
        self.h = self.h.clamp(Self::MIN_H, Self::MAX_H);
        // A position far off every screen is a typo, not a place.
        self.x = self.x.clamp(-4000, 16000);
        self.y = self.y.clamp(-4000, 16000);
        if let Some(o) = self.opacity {
            self.opacity = if o.is_finite() { Some(o.clamp(0.35, 1.0)) } else { None };
        }
        if parse_tint(&self.tint).is_none() { self.tint.clear(); }
        self.text_scale = if self.text_scale.is_finite() { self.text_scale.clamp(0.8, 1.4) } else { 1.0 };
    }
}
impl Default for WidgetCfg {
    fn default() -> Self {
        Self::at(24, 24, 260, 150)
    }
}

/// One sticky note: its text and its colour (`#rrggbb`, empty = glass).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub text: String,
    pub color: String,
}
/// Note colours offered in the widget, as `#rrggbb`.
pub const NOTE_COLORS: [&str; 6] = ["", "#f6c453", "#7bd88f", "#6cb8f5", "#f58fb1", "#b49af5"];

/// `#rrggbb` to (r, g, b) in 0..=1, for per-widget tints and note colours.
pub fn parse_tint(s: &str) -> Option<(f32, f32, f32)> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some((((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0))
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
    /// Glass blur strength 0 (plain tint) to 1 (strongest).
    #[serde(default = "default_blur")]
    pub glass_blur: f32,
    /// Snap to a grid while dragging.
    #[serde(default = "yes")]
    pub snap: bool,
    /// All notes; the widget shows `note_index`. Migrated from `note_text`.
    #[serde(default)]
    pub notes_list: Vec<Note>,
    #[serde(default)]
    pub note_index: usize,
    /// Clock: 0 = follow the bar setting, 1 = 24 h, 2 = 12 h.
    #[serde(default)]
    pub clock_format: u8,
    #[serde(default)]
    pub clock_seconds: bool,
    /// Clock offset from local time in minutes; `None` = local.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_tz_offset: Option<i32>,
    /// Folder the photo widget cycles through when slideshow is on.
    #[serde(default)]
    pub photo_folder: String,
    #[serde(default)]
    pub photo_slideshow: bool,
    /// Seconds per picture in slideshow mode.
    #[serde(default = "default_interval")]
    pub photo_interval: u32,
}
fn default_blur() -> f32 { 0.6 }
fn yes() -> bool { true }
fn default_interval() -> u32 { 60 }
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
            glass_blur: default_blur(),
            snap: true,
            notes_list: vec![],
            note_index: 0,
            clock_format: 0,
            clock_seconds: false,
            clock_tz_offset: None,
            photo_folder: String::new(),
            photo_slideshow: false,
            photo_interval: default_interval(),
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
        self.glass_blur = if self.glass_blur.is_finite() { self.glass_blur.clamp(0.0, 1.0) } else { default_blur() };
        self.clock_format = self.clock_format.min(2);
        if let Some(o) = self.clock_tz_offset { self.clock_tz_offset = Some(o.clamp(-12 * 60, 14 * 60)); }
        self.photo_interval = self.photo_interval.clamp(5, 3600);
        // Migration: the single sw.5 note becomes the first note.
        if self.notes_list.is_empty() && !self.note_text.is_empty() {
            self.notes_list.push(Note { text: self.note_text.clone(), color: String::new() });
        }
        self.notes_list.truncate(12);
        for n in &mut self.notes_list {
            if n.text.chars().count() > 4000 { n.text = n.text.chars().take(4000).collect(); }
            if parse_tint(&n.color).is_none() { n.color.clear(); }
        }
        if self.note_index >= self.notes_list.len() { self.note_index = self.notes_list.len().saturating_sub(1); }
        // Keep the legacy field in step so older builds still read a note.
        if let Some(n) = self.notes_list.get(self.note_index) { self.note_text = n.text.clone(); }
    }
}


/// Snap a dragged coordinate to the nearest grid line when close enough.
pub fn snap(v: i32, grid: i32, threshold: i32) -> i32 {
    if grid <= 1 { return v; }
    let near = (v as f32 / grid as f32).round() as i32 * grid;
    if (near - v).abs() <= threshold { near } else { v }
}

/// A ready-made arrangement: kind, x, y, w, h for a screen of `sw`×`sh`.
/// Presets: 0 = default columns, 1 = left column, 2 = corners, 3 = top row.
pub fn layout_preset(preset: u8, sw: i32, sh: i32) -> Vec<(WidgetKind, i32, i32, i32, i32)> {
    let d = Widgets::default();
    match preset {
        1 => WidgetKind::ALL.iter().enumerate().map(|(i, k)| {
            let c = d.get(*k);
            (*k, 24, 24 + i as i32 * ((sh - 48).max(200) / 8), c.w, ((sh - 48).max(200) / 8 - 12).clamp(90, 260))
        }).collect(),
        2 => {
            let spots = [(24, 24), (sw - 284, 24), (24, sh - 274), (sw - 304, sh - 214), (24, sh / 2 - 95), (sw - 304, sh / 2 - 75), (sw / 2 - 130, 24), (sw / 2 - 130, sh - 214)];
            WidgetKind::ALL.iter().zip(spots).map(|(k, (x, y))| { let c = d.get(*k); (*k, x.max(0), y.max(0), c.w, c.h) }).collect()
        }
        3 => WidgetKind::ALL.iter().enumerate().map(|(i, k)| {
            let c = d.get(*k);
            (*k, 24 + i as i32 * ((sw - 48).max(400) / 8), 24, ((sw - 48).max(400) / 8 - 12).clamp(150, 300), c.h)
        }).collect(),
        _ => WidgetKind::ALL.iter().map(|k| { let c = d.get(*k); (*k, c.x, c.y, c.w, c.h) }).collect(),
    }
}

/// Clock label for a time of day in seconds. `format`: 0/1 = 24 h, 2 = 12 h.
pub fn clock_label(day_secs: i64, format: u8, seconds: bool) -> String {
    let s = day_secs.rem_euclid(86_400);
    let (h, m, sec) = (s / 3600, (s / 60) % 60, s % 60);
    let tail = if seconds { format!(":{sec:02}") } else { String::new() };
    if format == 2 {
        format!("{}:{m:02}{tail} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" })
    } else {
        format!("{h}:{m:02}{tail}")
    }
}

/// One forecast day as a short line: name, low, high (already in the unit).
pub fn forecast_line(day: &str, low: i32, high: i32) -> String {
    format!("{day}  {low}° / {high}°")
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

/// Whether the strip behind the bar is painted solid: a maximised window ends
/// above the reserved strip, so the wallpaper would show between the islands.
/// On the desktop it stays clear. Full screen is separate (the bar leaves).
pub fn solid_bar_back(enabled: bool, maximized: bool, fullscreen: bool) -> bool {
    enabled && maximized && !fullscreen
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
    fn solid_back_only_behind_a_maximised_window() {
        // Desktop: clear, the wallpaper shows around the islands.
        assert!(!solid_bar_back(true, false, false));
        // Maximised window: plain strip, no wallpaper between the islands.
        assert!(solid_bar_back(true, true, false));
        // Setting off: never solid.
        assert!(!solid_bar_back(false, true, false));
        // Full screen is the hide setting's business, not the solid strip's.
        assert!(!solid_bar_back(true, true, true));
        assert!(!solid_bar_back(true, false, true));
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
    #[test]
    fn per_widget_style_and_migration() {
        // An old sw.5 config: no new fields at all.
        let mut w: Widgets = serde_json::from_str(r#"{"note_text":"hello","clock":{"enabled":true,"x":10,"y":20,"w":260,"h":130}}"#).unwrap();
        w.repair();
        assert_eq!((w.clock.x, w.clock.y), (10, 20));
        assert_eq!(w.notes_list.len(), 1);
        assert_eq!(w.notes_list[0].text, "hello");
        assert!(w.snap && w.glass_blur > 0.0);
        w.clock.opacity = Some(9.0);
        w.clock.tint = "red".into();
        w.clock.text_scale = 3.0;
        w.repair();
        assert_eq!(w.clock.opacity, Some(1.0));
        assert!(w.clock.tint.is_empty());
        assert_eq!(w.clock.text_scale, 1.4);
        assert_eq!(parse_tint("#ff8000"), Some((1.0, 128.0 / 255.0, 0.0)));
        assert_eq!(parse_tint("#xyz"), None);
    }
    #[test]
    fn snapping_layouts_and_clock() {
        assert_eq!(snap(103, 24, 8), 96);
        assert_eq!(snap(110, 24, 8), 110);
        assert_eq!(snap(50, 1, 8), 50);
        for preset in 0..4 {
            let l = layout_preset(preset, 1920, 1080);
            assert_eq!(l.len(), 8);
            assert!(l.iter().all(|(_, x, y, w, h)| *x >= 0 && *y >= 0 && *w >= 150 && *h >= 90));
        }
        assert_eq!(clock_label(13 * 3600 + 5 * 60 + 9, 1, true), "13:05:09");
        assert_eq!(clock_label(13 * 3600 + 5 * 60, 2, false), "1:05 PM");
        assert_eq!(clock_label(0, 2, false), "12:00 AM");
        assert_eq!(forecast_line("Tue", 3, 9), "Tue  3° / 9°");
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
