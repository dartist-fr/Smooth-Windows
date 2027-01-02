//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use crate::widgets::Widgets;
use crate::{rect, Rect};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });
choice!(
    /// Smooth Windows build: when the little pill at the top of the screen shows.
    /// `MouseTop` is kept only so old files still parse; it is migrated to
    /// `Off` on load and never shows the pill any more.
    TopPillMode { Off, Always, MouseTop }
);
choice!(
    /// Smooth Windows build: how an action display (volume, brightness,
    /// music, microphone) looks.
    OsdStyle { Circle, Arc, Bar, GlassPill, Minimal }
);
choice!(
    /// Smooth Windows build: where an action display appears.
    OsdPlace { BottomCenter, TopCenter, Center, BottomRight, TopRight }
);

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    ShowDesktop,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub rescue: Rescue,
    /// Smooth Windows build: width of each panel that opens from the bar.
    pub panels: Panels,
    /// Smooth Windows build: greatest width of each island in the bar itself.
    pub islands: IslandWidths,
    /// Smooth Windows build: desktop widgets.
    pub widgets: Widgets,
    /// Smooth Windows build: the little pill at the top of the screen.
    pub top_pill: TopPill,
    /// Smooth Windows build: the displays that pop up for the volume, the
    /// brightness, the music and the microphone.
    pub osd: Osd,
}

/// Smooth Windows build: the way back to normal Windows, and hiding the bar without
/// quitting. Both shortcuts are global, stored as text like `ctrl+alt+w`,
/// and can be changed in Settings -> Rescue. Never logged anywhere.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rescue {
    /// Restore the Windows taskbar and quit Smooth.
    pub back_to_windows: String,
    /// Hide or show the Smooth bar; Smooth keeps running.
    pub toggle_bar: String,
}
impl Default for Rescue {
    fn default() -> Self {
        Self { back_to_windows: Rescue::BACK.into(), toggle_bar: Rescue::TOGGLE.into() }
    }
}
impl Rescue {
    pub const BACK: &'static str = "ctrl+alt+w";
    pub const TOGGLE: &'static str = "ctrl+alt+b";
}

/// One global shortcut: modifiers plus one key, as a Windows virtual-key code.
/// Packed into a `u32` to hand to the keyboard hook: vk in the low 16 bits,
/// then ctrl/alt/shift/win as bits 16..20. Zero means none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub vk: u16,
}
impl Chord {
    pub fn pack(self) -> u32 {
        self.vk as u32 | (self.ctrl as u32) << 16 | (self.alt as u32) << 17 | (self.shift as u32) << 18 | (self.win as u32) << 19
    }
    pub fn unpack(v: u32) -> Option<Chord> {
        let vk = (v & 0xffff) as u16;
        (vk != 0).then_some(Chord { ctrl: v & 1 << 16 != 0, alt: v & 1 << 17 != 0, shift: v & 1 << 18 != 0, win: v & 1 << 19 != 0, vk })
    }
    /// The name of the key alone, as stored and as shown (upper case when shown).
    pub fn key_name(vk: u16) -> Option<&'static str> {
        Some(match vk {
            0x30..=0x39 | 0x41..=0x5a => return None, // handled by the caller, it is one character
            0x70..=0x7b => ["f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12"][(vk - 0x70) as usize],
            0x20 => "space",
            0x0d => "enter",
            0x09 => "tab",
            0x1b => "esc",
            0x08 => "backspace",
            0x2e => "del",
            0x2d => "insert",
            0x24 => "home",
            0x23 => "end",
            0x21 => "pageup",
            0x22 => "pagedown",
            0x25 => "left",
            0x26 => "up",
            0x27 => "right",
            0x28 => "down",
            _ => return None,
        })
    }
    fn key_of(name: &str) -> Option<u16> {
        let b = name.as_bytes();
        if b.len() == 1 && (b[0].is_ascii_digit() || b[0].is_ascii_lowercase()) {
            return Some(b[0].to_ascii_uppercase() as u16);
        }
        (0x20..=0x7bu16).find(|vk| Self::key_name(*vk) == Some(name))
    }
    /// Parse `ctrl+alt+w`. A modifier is required, and Shift alone is not
    /// enough: the shortcut must not be something typed by accident.
    pub fn parse(text: &str) -> Option<Chord> {
        let mut c = Chord { ctrl: false, alt: false, shift: false, win: false, vk: 0 };
        for part in text.trim().to_ascii_lowercase().split('+').map(str::trim) {
            match part {
                "ctrl" | "control" => c.ctrl = true,
                "alt" => c.alt = true,
                "shift" => c.shift = true,
                "win" | "windows" | "super" => c.win = true,
                name if c.vk == 0 => c.vk = Self::key_of(name)?,
                _ => return None,
            }
        }
        c.valid().then_some(c)
    }
    /// What is stored in the config file.
    pub fn text(self) -> String {
        let mut parts: Vec<String> = vec![];
        for (on, name) in [(self.ctrl, "ctrl"), (self.alt, "alt"), (self.shift, "shift"), (self.win, "win")] {
            if on {
                parts.push(name.into());
            }
        }
        parts.push(self.key_label().to_ascii_lowercase());
        parts.join("+")
    }
    /// What the settings show, e.g. `Ctrl + Alt + W`.
    pub fn label(self) -> String {
        let mut parts: Vec<&str> = vec![];
        for (on, name) in [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift"), (self.win, "Win")] {
            if on {
                parts.push(name);
            }
        }
        let key = self.key_label();
        let mut out = parts.join(" + ");
        if !out.is_empty() {
            out.push_str(" + ");
        }
        out + &key
    }
    fn key_label(self) -> String {
        match self.vk {
            0x30..=0x39 | 0x41..=0x5a => (self.vk as u8 as char).to_string(),
            vk => Self::key_name(vk).unwrap_or("?").to_ascii_uppercase(),
        }
    }
    /// Usable as a rescue shortcut: a real modifier, a known key, and not a
    /// combination Smooth or Windows already owns (Win+1..9, Win+A/N/B/V/S/Q,
    /// Win+Ctrl+V, Alt+Tab, Ctrl+Esc, Alt+F4, Ctrl+Alt+Del, Win+L, ...).
    pub fn valid(self) -> bool {
        if !(self.ctrl || self.alt || self.win) || Self::key_of(&self.key_label().to_ascii_lowercase()) != Some(self.vk) {
            return false;
        }
        let (c, a, s, w, vk) = (self.ctrl, self.alt, self.shift, self.win, self.vk);
        let taken = w && !c && !a && (matches!(vk, 0x31..=0x39) || !s && matches!(vk, 0x41 | 0x42 | 0x4c | 0x4e | 0x51 | 0x53 | 0x56))
            || w && c && !a && !s && vk == 0x56
            || a && !c && !w && vk == 0x09
            || c && !a && !s && !w && vk == 0x1b
            || a && !c && !s && !w && vk == 0x73
            || c && a && !s && !w && vk == 0x2e;
        !taken
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Smooth Windows build: leave while something is full screen on that screen.
    pub hide_fullscreen: bool,
    /// Smooth Windows build: solid strip behind the bar while a window is maximised.
    pub solid_when_maximized: bool,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    /// Smooth Windows build: how much icons grow under the pointer (1.1–1.8).
    pub magnify_strength: f32,
    /// Smooth Windows build: height of the bar islands (34–52); the pill is 6 more.
    pub height: f32,
    /// Smooth Windows build: pictures of an app's windows while pointing at it.
    pub previews: bool,
    /// Smooth Windows build: microphone/camera lights in the status island.
    pub privacy_lights: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
    pub const HEIGHT_MIN: f32 = 34.0;
    pub const HEIGHT_MAX: f32 = 52.0;
    pub const HEIGHT_DEFAULT: f32 = 40.0;
    pub const MAGNIFY_MIN: f32 = 1.1;
    pub const MAGNIFY_MAX: f32 = 1.8;
    pub const MAGNIFY_DEFAULT: f32 = 1.4;
    /// The island height actually used, whatever the file says.
    pub fn height(&self) -> f32 {
        if self.height.is_finite() { self.height.clamp(Self::HEIGHT_MIN, Self::HEIGHT_MAX) } else { Self::HEIGHT_DEFAULT }
    }
    pub fn magnify_strength(&self) -> f32 {
        if self.magnify_strength.is_finite() { self.magnify_strength.clamp(Self::MAGNIFY_MIN, Self::MAGNIFY_MAX) } else { Self::MAGNIFY_DEFAULT }
    }
}

/// Smooth Windows build: the little pill at the top of the screen. It says
/// what is playing, a running timer, the last copy or what is on the shelf,
/// and opens media controls on a click. Original implementation of a
/// common idea; no code or design taken from other docks.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TopPill {
    pub mode: TopPillMode,
}
impl Default for TopPill {
    fn default() -> Self { Self { mode: TopPillMode::Off } }
}
/// What the top pill is showing, most urgent first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopPillFace { Timer, Music, Copy, Shelf, Clock }
pub fn top_pill_face(timer: bool, music: bool, copy: bool, shelf: bool) -> TopPillFace {
    match (timer, music, copy, shelf) {
        (true, ..) => TopPillFace::Timer,
        (_, true, ..) => TopPillFace::Music,
        (_, _, true, _) => TopPillFace::Copy,
        (_, _, _, true) => TopPillFace::Shelf,
        _ => TopPillFace::Clock,
    }
}
/// Whether the top pill is on screen. Full screen always wins. The old
/// mouse-at-the-top mode never shows it any more: it is migrated to `Off`
/// on load, and this stays false even if a caller still holds it.
pub fn top_pill_shown(mode: TopPillMode, visible: bool, covered: bool, _mouse_top: bool, _expanded: bool) -> bool {
    visible && !covered && match mode {
        TopPillMode::Off | TopPillMode::MouseTop => false,
        TopPillMode::Always => true,
    }
}

/// Smooth Windows build: the little display that pops up when the volume,
/// the brightness or the microphone changes. Music playing or pausing
/// shows nothing (removed in sw.12 at the user's request). `style` is the
/// choice for everything at once (the settings copy it into the three
/// per-action styles); each action can then be given its own look.
/// `accent` is `#rrggbb`, or empty to follow the theme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Osd {
    pub style: OsdStyle,
    pub volume: OsdStyle,
    pub brightness: OsdStyle,
    pub mic: OsdStyle,
    pub place: OsdPlace,
    /// How big the display is, as a multiple of its usual size (0.7–1.6).
    pub size: f32,
    /// How long it stays before fading away (0.8–4.0 seconds).
    pub seconds: f32,
    pub accent: String,
}
impl Default for Osd {
    fn default() -> Self {
        Self {
            style: OsdStyle::Circle,
            volume: OsdStyle::Circle,
            brightness: OsdStyle::Circle,
            mic: OsdStyle::GlassPill,
            place: OsdPlace::BottomCenter,
            size: Self::SIZE_DEFAULT,
            seconds: Self::SECONDS_DEFAULT,
            accent: String::new(),
        }
    }
}
impl Osd {
    pub const SIZE_MIN: f32 = 0.7;
    pub const SIZE_MAX: f32 = 1.6;
    pub const SIZE_DEFAULT: f32 = 1.0;
    pub const SECONDS_MIN: f32 = 0.8;
    pub const SECONDS_MAX: f32 = 4.0;
    pub const SECONDS_DEFAULT: f32 = 1.6;
    /// The size actually used, whatever the file says.
    pub fn size(&self) -> f32 {
        if self.size.is_finite() { self.size.clamp(Self::SIZE_MIN, Self::SIZE_MAX) } else { Self::SIZE_DEFAULT }
    }
    /// The staying time actually used, whatever the file says.
    pub fn seconds(&self) -> f32 {
        if self.seconds.is_finite() { self.seconds.clamp(Self::SECONDS_MIN, Self::SECONDS_MAX) } else { Self::SECONDS_DEFAULT }
    }
    pub fn repair(&mut self) {
        self.size = self.size();
        self.seconds = self.seconds();
        if !self.accent.is_empty() && Color::parse(&self.accent).is_none() {
            self.accent.clear();
        }
    }
}

/// A share of a whole, as an action display draws it: 0–1, and a broken
/// value counts as nothing.
pub fn osd_frac(f: f32) -> f32 {
    if f.is_finite() { f.clamp(0.0, 1.0) } else { 0.0 }
}

/// How many degrees of its ring an action display fills for this share:
/// a full turn for the circle, half a turn for the arc, and nothing for
/// the styles that draw no ring.
pub fn osd_sweep(style: OsdStyle, frac: f32) -> f32 {
    match style {
        OsdStyle::Circle => 360.0 * osd_frac(frac),
        OsdStyle::Arc => 180.0 * osd_frac(frac),
        OsdStyle::Bar | OsdStyle::GlassPill | OsdStyle::Minimal => 0.0,
    }
}

/// Smooth Windows build: the close cross of one Alt+Tab tile, top right
/// of the tile, always shown so it can be found with the mouse while Alt
/// is held, as in the native switcher. 28 px square: a comfortable
/// target that stays inside the tile's title row.
pub fn switcher_close_rect(tile: Rect) -> Rect {
    rect(tile.right() - 32.0, tile.y + 1.0, 28.0, 28.0)
}

/// Smooth Windows build: which tile is selected after the tile at
/// `closed` was closed from the switcher and `remaining` are left. The
/// same window stays selected when one before it goes; closing the
/// selected one hands the selection to the next, or to the new last.
pub fn switcher_selected_after_close(selected: usize, closed: usize, remaining: usize) -> usize {
    if remaining == 0 {
        0
    } else if closed < selected {
        selected - 1
    } else {
        selected.min(remaining - 1)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

/// Smooth Windows build: how wide each panel that opens from the bar is, in
/// interface units. Defaults are the widths the panels always had.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Panels {
    /// Music, calendar, notifications and the rest of the pill's panel.
    pub home: f32,
    pub start: f32,
    pub clips: f32,
    pub quick: f32,
    pub weather: f32,
    pub update: f32,
}
/// One panel whose width can be set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKind { Home, Start, Clips, Quick, Weather, Update }
impl PanelKind {
    pub const ALL: [PanelKind; 6] = [Self::Home, Self::Start, Self::Clips, Self::Quick, Self::Weather, Self::Update];
    /// (default, smallest usable, largest) width.
    pub fn bounds(self) -> (f32, f32, f32) {
        match self {
            Self::Home => (456.0, 320.0, 720.0),
            Self::Start => (640.0, 420.0, 960.0),
            Self::Clips => (800.0, 480.0, 1100.0),
            Self::Quick => (384.0, 300.0, 560.0),
            Self::Weather => (400.0, 300.0, 600.0),
            Self::Update => (440.0, 340.0, 640.0),
        }
    }
}
impl Default for Panels {
    fn default() -> Self {
        Self { home: 456.0, start: 640.0, clips: 800.0, quick: 384.0, weather: 400.0, update: 440.0 }
    }
}
impl Panels {
    pub fn get(&self, k: PanelKind) -> f32 {
        match k { PanelKind::Home => self.home, PanelKind::Start => self.start, PanelKind::Clips => self.clips, PanelKind::Quick => self.quick, PanelKind::Weather => self.weather, PanelKind::Update => self.update }
    }
    pub fn set(&mut self, k: PanelKind, w: f32) {
        let (d, lo, hi) = k.bounds();
        let w = if w.is_finite() { w.clamp(lo, hi).round() } else { d };
        match k { PanelKind::Home => self.home = w, PanelKind::Start => self.start = w, PanelKind::Clips => self.clips = w, PanelKind::Quick => self.quick = w, PanelKind::Weather => self.weather = w, PanelKind::Update => self.update = w }
    }
    pub fn repair(&mut self) {
        for k in PanelKind::ALL { let w = self.get(k); self.set(k, w); }
    }
}

/// Smooth Windows build: how wide each island in the bar itself may grow, in
/// interface units. A cap, not a fixed width: an island with little to say
/// stays narrower, and the defaults are the greatest widths the islands
/// always had, so nothing changes until a slider moves. Past the cap the
/// content gives way in order: long titles truncate, secondary words and
/// icons drop, the apps island shows fewer icons behind its "more" button.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IslandWidths {
    /// The pill while music or a video plays: cover, title, visualiser.
    pub media: f32,
    /// Weather, quick settings and the clock in one island.
    pub status: f32,
    /// Start and the app icons.
    pub apps: f32,
    pub memory: f32,
    pub cpu: f32,
    pub disk: f32,
    pub network: f32,
    pub ai: f32,
    pub github: f32,
    pub screen_time: f32,
    pub wallpaper: f32,
    pub tray: f32,
}
/// One island whose greatest width can be set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IslandWidthKind { Media, Status, Apps, Memory, Cpu, Disk, Network, Ai, Github, ScreenTime, Wallpaper, Tray }
impl IslandWidthKind {
    pub const ALL: [IslandWidthKind; 12] = [
        Self::Media, Self::Status, Self::Apps, Self::Memory, Self::Cpu, Self::Disk,
        Self::Network, Self::Ai, Self::Github, Self::ScreenTime, Self::Wallpaper, Self::Tray,
    ];
    /// (default, smallest usable, largest) greatest width.
    pub fn bounds(self) -> (f32, f32, f32) {
        match self {
            // 8 + cover 30 + 10 + title up to 210 + 14 + wave 26 + 16.
            Self::Media => (314.0, 170.0, 520.0),
            Self::Status => (420.0, 200.0, 560.0),
            Self::Apps => (1200.0, 160.0, 1400.0),
            Self::Memory => (200.0, 90.0, 320.0),
            Self::Cpu => (200.0, 90.0, 320.0),
            Self::Disk => (200.0, 90.0, 320.0),
            Self::Network => (260.0, 110.0, 400.0),
            Self::Ai => (240.0, 60.0, 420.0),
            Self::Github => (260.0, 110.0, 400.0),
            Self::ScreenTime => (200.0, 90.0, 320.0),
            Self::Wallpaper => (84.0, 48.0, 200.0),
            Self::Tray => (420.0, 80.0, 640.0),
        }
    }
}
impl Default for IslandWidths {
    fn default() -> Self {
        let mut w = Self { media: 0.0, status: 0.0, apps: 0.0, memory: 0.0, cpu: 0.0, disk: 0.0, network: 0.0, ai: 0.0, github: 0.0, screen_time: 0.0, wallpaper: 0.0, tray: 0.0 };
        for k in IslandWidthKind::ALL { w.set(k, k.bounds().0); }
        w
    }
}
impl IslandWidths {
    pub fn get(&self, k: IslandWidthKind) -> f32 {
        match k {
            IslandWidthKind::Media => self.media, IslandWidthKind::Status => self.status,
            IslandWidthKind::Apps => self.apps, IslandWidthKind::Memory => self.memory,
            IslandWidthKind::Cpu => self.cpu, IslandWidthKind::Disk => self.disk,
            IslandWidthKind::Network => self.network, IslandWidthKind::Ai => self.ai,
            IslandWidthKind::Github => self.github, IslandWidthKind::ScreenTime => self.screen_time,
            IslandWidthKind::Wallpaper => self.wallpaper, IslandWidthKind::Tray => self.tray,
        }
    }
    pub fn set(&mut self, k: IslandWidthKind, w: f32) {
        let (d, lo, hi) = k.bounds();
        let w = if w.is_finite() { w.clamp(lo, hi).round() } else { d };
        match k {
            IslandWidthKind::Media => self.media = w, IslandWidthKind::Status => self.status = w,
            IslandWidthKind::Apps => self.apps = w, IslandWidthKind::Memory => self.memory = w,
            IslandWidthKind::Cpu => self.cpu = w, IslandWidthKind::Disk => self.disk = w,
            IslandWidthKind::Network => self.network = w, IslandWidthKind::Ai => self.ai = w,
            IslandWidthKind::Github => self.github = w, IslandWidthKind::ScreenTime => self.screen_time = w,
            IslandWidthKind::Wallpaper => self.wallpaper = w, IslandWidthKind::Tray => self.tray = w,
        }
    }
    pub fn repair(&mut self) {
        for k in IslandWidthKind::ALL { let w = self.get(k); self.set(k, w); }
    }
    /// The cap that applies to one island of the bar, if it has one. The pill
    /// is capped only while it shows media; the desktop button is fixed.
    pub fn cap(&self, i: Island) -> Option<f32> {
        Some(match i {
            Island::Pill => self.media,
            Island::Status => self.status,
            Island::Apps => self.apps,
            Island::Memory => self.memory,
            Island::Cpu => self.cpu,
            Island::Disk => self.disk,
            Island::Network => self.network,
            Island::Ai => self.ai,
            Island::Github => self.github,
            Island::ScreenTime => self.screen_time,
            Island::Wallpaper => self.wallpaper,
            Island::Tray => self.tray,
            Island::ShowDesktop => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    /// Smooth Windows build: global shortcut opening quick search; empty is off.
    pub shortcut: String,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            // Smooth Windows build: no update checks unless switched on.
            updates: false,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            hide_fullscreen: true,
            solid_when_maximized: true,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            magnify_strength: Bar::MAGNIFY_DEFAULT,
            height: Bar::HEIGHT_DEFAULT,
            previews: true,
            privacy_lights: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: false, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, shortcut: "alt+space".into(), files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: false, codes: false, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: false }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: false, claude: false, codex: false, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            rescue: section(&t, "rescue"),
            widgets: section(&t, "widgets"),
            panels: section(&t, "panels"),
            islands: section(&t, "islands"),
            top_pill: section(&t, "top_pill"),
            osd: section(&t, "osd"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        // A rescue shortcut that cannot work falls back to its default; the
        // two must differ, or hiding the bar would also quit Smooth.
        let back = Chord::parse(&self.rescue.back_to_windows).unwrap_or_else(|| Chord::parse(Rescue::BACK).unwrap());
        let mut toggle = Chord::parse(&self.rescue.toggle_bar).unwrap_or_else(|| Chord::parse(Rescue::TOGGLE).unwrap());
        if toggle == back {
            toggle = [Rescue::TOGGLE, Rescue::BACK].iter().filter_map(|d| Chord::parse(d)).find(|d| *d != back).unwrap();
        }
        self.rescue.back_to_windows = back.text();
        self.rescue.toggle_bar = toggle.text();
        self.bar.height = self.bar.height();
        self.bar.magnify_strength = self.bar.magnify_strength();
        // Quick search: empty is off; a broken or clashing shortcut falls
        // back to Alt+Space, unless a rescue shortcut already owns it.
        if !self.search.shortcut.trim().is_empty() {
            let want = Chord::parse(&self.search.shortcut).filter(|c| *c != back && *c != toggle);
            self.search.shortcut = match want {
                Some(c) => c.text(),
                None => ["alt+space", "ctrl+alt+space"].iter().filter_map(|d| Chord::parse(d)).find(|d| *d != back && *d != toggle).map(|c| c.text()).unwrap_or_default(),
            };
        }
        self.widgets.repair();
        self.panels.repair();
        self.islands.repair();
        self.osd.repair();
        // The mouse-at-the-top pill is gone; a file that still asks for it
        // gets the pill switched off instead of a pill that never comes.
        if self.top_pill.mode == TopPillMode::MouseTop {
            self.top_pill.mode = TopPillMode::Off;
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn rescue_shortcuts_parse_validate_and_round_trip() {
        let c = Config::default();
        assert_eq!((c.rescue.back_to_windows.as_str(), c.rescue.toggle_bar.as_str()), ("ctrl+alt+w", "ctrl+alt+b"));
        assert_eq!(Chord::parse("ctrl+alt+w").unwrap().label(), "Ctrl + Alt + W");
        assert_eq!(Chord::parse(" WIN + shift + F9 ").unwrap().text(), "shift+win+f9");
        assert_eq!(Chord::unpack(Chord::parse("ctrl+alt+b").unwrap().pack()), Chord::parse("ctrl+alt+b"));
        // No modifier, Shift alone, unknown keys and Smooth/Windows combos are refused.
        for bad in ["w", "shift+w", "ctrl+banana", "win+a", "win+3", "win+shift+3", "win+ctrl+v", "alt+tab", "ctrl+esc", "alt+f4", "ctrl+alt+del", "win+l", "ctrl+alt"] {
            assert_eq!(Chord::parse(bad), None, "{bad}");
        }
        let saved = Config::parse("[rescue]\nback_to_windows = \"ctrl+shift+q\"\ntoggle_bar = \"alt+f8\"");
        assert_eq!((saved.rescue.back_to_windows.as_str(), saved.rescue.toggle_bar.as_str()), ("ctrl+shift+q", "alt+f8"));
        assert_eq!(Config::parse(&toml::to_string_pretty(&saved).unwrap()), saved);
        // Broken or duplicated values fall back to distinct defaults.
        let fixed = Config::parse("[rescue]\nback_to_windows = \"nope\"\ntoggle_bar = \"ctrl+alt+w\"");
        assert_eq!((fixed.rescue.back_to_windows.as_str(), fixed.rescue.toggle_bar.as_str()), ("ctrl+alt+w", "ctrl+alt+b"));
        let dup = Config::parse("[rescue]\nback_to_windows = \"ctrl+alt+b\"\ntoggle_bar = \"ctrl+alt+b\"");
        assert_ne!(dup.rescue.back_to_windows, dup.rescue.toggle_bar);
    }

    #[test]
    fn widgets_and_fullscreen_hide_round_trip() {
        // An old config file knows neither: full-screen hide on, widgets shown.
        let old = Config::parse("[bar]\nhide = \"never\"");
        assert!(old.bar.hide_fullscreen);
        assert!(old.bar.solid_when_maximized);
        assert!(old.widgets.clock.enabled && old.widgets.photo.enabled);
        let mut c = Config::default();
        c.bar.hide_fullscreen = false;
        c.bar.solid_when_maximized = false;
        c.widgets.locked = true;
        c.widgets.opacity = 0.5;
        c.widgets.clock.x = 400;
        c.widgets.notes.enabled = false;
        c.widgets.note_text = "Courses\nLait".into();
        // The single note is migrated into the notes list on load.
        c.widgets.notes_list = vec![crate::widgets::Note { text: "Courses\nLait".into(), color: String::new() }];
        c.widgets.shortcut_paths = vec!["C:\\Jeux".into()];
        c.widgets.photo_path = "C:\\Images\\chat.jpg".into();
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn panel_widths_default_to_the_old_sizes_and_round_trip() {
        // An old config file knows no [panels]: the widths the panels always had.
        let old = Config::parse("[bar]\nhide = \"never\"");
        assert_eq!(old.panels, Panels::default());
        for k in PanelKind::ALL { assert_eq!(old.panels.get(k), k.bounds().0); }
        let mut c = Config::default();
        c.panels.set(PanelKind::Home, 340.0);
        c.panels.set(PanelKind::Clips, 620.0);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        // Out of bounds and broken values are clamped or fall back.
        let wide = Config::parse("[panels]\nhome = 5000.0\nquick = 10.0\nstart = 700.0\n");
        assert_eq!((wide.panels.home, wide.panels.quick, wide.panels.start), (720.0, 300.0, 700.0));
        let mut p = Panels::default();
        p.set(PanelKind::Home, f32::NAN);
        assert_eq!(p.home, 456.0);
    }
    #[test]
    fn island_widths_default_to_the_old_maxima_and_round_trip() {
        // An old config file knows no [islands]: the greatest widths the
        // islands always had, and the sw.7 panel widths beside them survive.
        let old = Config::parse("[panels]\nhome = 377.0\n");
        assert_eq!(old.islands, IslandWidths::default());
        assert_eq!(old.panels.home, 377.0);
        for k in IslandWidthKind::ALL { assert_eq!(old.islands.get(k), k.bounds().0); }
        let mut c = Config::default();
        c.islands.set(IslandWidthKind::Media, 220.0);
        c.islands.set(IslandWidthKind::Status, 300.0);
        c.islands.set(IslandWidthKind::Apps, 500.0);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        // Out of bounds and broken values are clamped or fall back.
        let wide = Config::parse("[islands]\nmedia = 5000.0\nstatus = 10.0\napps = 640.0\n");
        assert_eq!((wide.islands.media, wide.islands.status, wide.islands.apps), (520.0, 200.0, 640.0));
        let mut w = IslandWidths::default();
        w.set(IslandWidthKind::Media, f32::NAN);
        assert_eq!(w.media, 314.0);
        assert_eq!(w.cap(Island::Pill), Some(314.0));
        assert_eq!(w.cap(Island::ShowDesktop), None);
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
    #[test]
    fn sw10_extras_default_clamp_and_round_trip() {
        // An old (sw.9) config knows none of these: magnify as before,
        // bar 40 high, previews and privacy lights on, top pill off
        // (mouse-at-the-top until sw.10, migrated since), quick search
        // on Alt+Space.
        let old = Config::parse("[bar]\nhide = \"never\"\n");
        assert_eq!((old.bar.height, old.bar.magnify_strength), (40.0, 1.4));
        assert!(old.bar.previews && old.bar.privacy_lights);
        assert_eq!(old.top_pill.mode, TopPillMode::Off);
        assert_eq!(old.search.shortcut, "alt+space");
        assert_eq!(Chord::parse("alt+space").unwrap().label(), "Alt + SPACE");
        let mut c = Config::default();
        c.bar.height = 48.0;
        c.bar.magnify_strength = 1.7;
        c.bar.previews = false;
        c.top_pill.mode = TopPillMode::Always;
        c.search.shortcut = "ctrl+space".into();
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        // Out of bounds clamp; broken values fall back.
        let wide = Config::parse("[bar]\nheight = 500.0\nmagnify_strength = 9.0\n");
        assert_eq!((wide.bar.height, wide.bar.magnify_strength), (52.0, 1.8));
        let tiny = Config::parse("[bar]\nheight = 3.0\nmagnify_strength = 0.5\n");
        assert_eq!((tiny.bar.height, tiny.bar.magnify_strength), (34.0, 1.1));
        // Empty shortcut is off; a clash with rescue falls back.
        assert_eq!(Config::parse("[search]\nshortcut = \"\"\n").search.shortcut, "");
        assert_eq!(Config::parse("[search]\nshortcut = \"ctrl+alt+w\"\n").search.shortcut, "alt+space");
        assert_eq!(Config::parse("[search]\nshortcut = \"banana\"\n").search.shortcut, "alt+space");
    }
    #[test]
    fn top_pill_face_and_visibility() {
        assert_eq!(top_pill_face(true, true, true, true), TopPillFace::Timer);
        assert_eq!(top_pill_face(false, true, true, true), TopPillFace::Music);
        assert_eq!(top_pill_face(false, false, true, true), TopPillFace::Copy);
        assert_eq!(top_pill_face(false, false, false, true), TopPillFace::Shelf);
        assert_eq!(top_pill_face(false, false, false, false), TopPillFace::Clock);
        assert!(top_pill_shown(TopPillMode::Always, true, false, false, false));
        assert!(!top_pill_shown(TopPillMode::Always, true, true, true, true));
        assert!(!top_pill_shown(TopPillMode::Off, true, false, true, true));
        // The old mouse-at-the-top mode never shows the pill any more,
        // whatever the mouse does.
        assert!(!top_pill_shown(TopPillMode::MouseTop, true, false, false, false));
        assert!(!top_pill_shown(TopPillMode::MouseTop, true, false, true, false));
        assert!(!top_pill_shown(TopPillMode::MouseTop, true, false, false, true));
        assert!(!top_pill_shown(TopPillMode::Always, false, false, true, true));
    }
    #[test]
    fn mouse_top_pill_migrates_to_off() {
        // A sw.10 file: the mode still parses, then repair switches it off.
        let old = Config::parse("[top_pill]\nmode = \"mouse-top\"\n");
        assert_eq!(old.top_pill.mode, TopPillMode::Off);
        // Always is a choice that stays, and no file at all means off.
        assert_eq!(Config::parse("[top_pill]\nmode = \"always\"\n").top_pill.mode, TopPillMode::Always);
        assert_eq!(Config::default().top_pill.mode, TopPillMode::Off);
        assert_eq!(TopPill::default().mode, TopPillMode::Off);
        assert_eq!(TopPillMode::default(), TopPillMode::Off);
        // The migrated value is what gets saved back.
        assert_eq!(Config::parse(&toml::to_string_pretty(&old).unwrap()).top_pill.mode, TopPillMode::Off);
    }
    #[test]
    fn osd_defaults_and_round_trip() {
        // An old config knows no [osd]: circle for volume and brightness,
        // glass pill for music and microphone, bottom centre, theme colour.
        let old = Config::parse("[bar]\nhide = \"never\"\n");
        assert_eq!(old.osd, Osd::default());
        assert_eq!((old.osd.style, old.osd.volume, old.osd.brightness), (OsdStyle::Circle, OsdStyle::Circle, OsdStyle::Circle));
        assert_eq!(old.osd.mic, OsdStyle::GlassPill);
        assert_eq!(old.osd.place, OsdPlace::BottomCenter);
        assert_eq!((old.osd.size(), old.osd.seconds(), old.osd.accent.as_str()), (1.0, 1.6, ""));
        assert_eq!((OsdStyle::default(), OsdPlace::default()), (OsdStyle::Circle, OsdPlace::BottomCenter));
        // A file that sets one thing keeps the defaults for the rest.
        // A sw.11 file still carrying the removed music style parses, the
        // key is simply ignored, and the rest is kept.
        let one = Config::parse("[osd]\nmedia = \"minimal\"\nvolume = \"bar\"\n");
        assert_eq!((one.osd.volume, one.osd.mic), (OsdStyle::Bar, OsdStyle::GlassPill));
        let saved = toml::to_string_pretty(&one).unwrap();
        let osd = saved.split("[osd]").nth(1).unwrap();
        assert!(!osd.contains("media"));
        let mut c = Config::default();
        c.osd.style = OsdStyle::Arc;
        c.osd.volume = OsdStyle::Bar;
        c.osd.brightness = OsdStyle::Minimal;
        c.osd.mic = OsdStyle::Arc;
        c.osd.place = OsdPlace::TopRight;
        c.osd.size = 1.25;
        c.osd.seconds = 2.5;
        c.osd.accent = "#7aa2f7".into();
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        for place in OsdPlace::ALL {
            let mut c = Config::default();
            c.osd.place = *place;
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()).osd.place, *place);
        }
    }
    #[test]
    fn osd_values_are_clamped_and_repaired() {
        let wide = Config::parse("[osd]\nsize = 9.0\nseconds = 60.0\n");
        assert_eq!((wide.osd.size, wide.osd.seconds), (Osd::SIZE_MAX, Osd::SECONDS_MAX));
        let tiny = Config::parse("[osd]\nsize = 0.1\nseconds = 0.0\n");
        assert_eq!((tiny.osd.size, tiny.osd.seconds), (Osd::SIZE_MIN, Osd::SECONDS_MIN));
        // Broken numbers fall back to the defaults, in the file and in hand.
        let mut o = Osd { size: f32::NAN, seconds: f32::INFINITY, ..Osd::default() };
        assert_eq!((o.size(), o.seconds()), (Osd::SIZE_DEFAULT, Osd::SECONDS_DEFAULT));
        o.repair();
        assert_eq!((o.size, o.seconds), (Osd::SIZE_DEFAULT, Osd::SECONDS_DEFAULT));
        // An accent that is no colour follows the theme again; a real one stays.
        assert_eq!(Config::parse("[osd]\naccent = \"red\"\n").osd.accent, "");
        assert_eq!(Config::parse("[osd]\naccent = \"#f472b6\"\n").osd.accent, "#f472b6");
        assert_eq!(Config::parse("[osd]\naccent = \"\"\n").osd.accent, "");
    }
    #[test]
    fn osd_sweep_fills_its_ring() {
        assert_eq!(osd_frac(0.5), 0.5);
        assert_eq!((osd_frac(-1.0), osd_frac(2.0), osd_frac(f32::NAN)), (0.0, 1.0, 0.0));
        assert_eq!(osd_sweep(OsdStyle::Circle, 0.0), 0.0);
        assert_eq!(osd_sweep(OsdStyle::Circle, 0.5), 180.0);
        assert_eq!(osd_sweep(OsdStyle::Circle, 1.0), 360.0);
        assert_eq!(osd_sweep(OsdStyle::Arc, 0.0), 0.0);
        assert_eq!(osd_sweep(OsdStyle::Arc, 0.5), 90.0);
        assert_eq!(osd_sweep(OsdStyle::Arc, 1.0), 180.0);
        // Out of bounds shares clamp instead of overdrawing the ring.
        assert_eq!(osd_sweep(OsdStyle::Circle, 1.5), 360.0);
        assert_eq!(osd_sweep(OsdStyle::Arc, -0.5), 0.0);
        assert_eq!(osd_sweep(OsdStyle::Circle, f32::NAN), 0.0);
        // The styles without a ring sweep nothing.
        for style in [OsdStyle::Bar, OsdStyle::GlassPill, OsdStyle::Minimal] {
            assert_eq!(osd_sweep(style, 0.5), 0.0);
            assert_eq!(osd_sweep(style, 1.0), 0.0);
        }
    }

    #[test]
    fn switcher_close_cross_is_top_right_and_inside_the_tile() {
        let tile = rect(100.0, 50.0, 330.0, 236.0);
        let x = switcher_close_rect(tile);
        assert_eq!((x.x, x.y, x.w, x.h), (398.0, 51.0, 28.0, 28.0));
        assert!(x.contains(x.cx(), x.cy()));
        assert!(x.right() <= tile.right() && x.y >= tile.y);
        // The middle of the tile and its title are not the cross.
        assert!(!x.contains(tile.cx(), tile.cy()));
        assert!(!x.contains(tile.x + 40.0, tile.y + 14.0));
        // Even a narrow tile keeps the cross inside it.
        let small = rect(0.0, 0.0, 120.0, 100.0);
        let x = switcher_close_rect(small);
        assert!(x.x >= small.x && x.right() <= small.right());
    }

    #[test]
    fn switcher_selection_survives_closing_a_window() {
        // Closing before the selection: same window stays selected.
        assert_eq!(switcher_selected_after_close(2, 0, 3), 1);
        // Closing the selected one: the next takes its place.
        assert_eq!(switcher_selected_after_close(1, 1, 3), 1);
        // Closing the selected last one: the new last is selected.
        assert_eq!(switcher_selected_after_close(3, 3, 3), 2);
        // Closing after the selection changes nothing.
        assert_eq!(switcher_selected_after_close(0, 2, 3), 0);
        // Closing the only window leaves a harmless zero.
        assert_eq!(switcher_selected_after_close(0, 0, 0), 0);
    }
}
