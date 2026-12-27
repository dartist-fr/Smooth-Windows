//! Smooth Windows build: desktop widgets.
//!
//! Each widget is its own small layered window sitting on the desktop, behind
//! the foreground window but in front of the wallpaper (see `place`), drawn in the same glass colours as the bar. They can be
//! dragged and resized with the mouse; where they are is kept in the config.
//! A right click locks or unlocks them. The window procedure only writes down
//! what happened, like `win.rs`; the program reads it later.
use crate::state::State;
use smooth_core::color::Color;
use smooth_core::config::Units;
use smooth_core::date::{clock, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{capital, long_date, month_year, tr, weekday_short};
use smooth_core::widgets::{bytes, month_cells, WidgetKind};
use smooth_platform::image::{self, Pixels};
use smooth_platform::media;
use smooth_platform::util::{hwnd, id};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// What a widget asked for, in the order it happened.
#[derive(Clone, Debug)]
pub enum DeskEv {
    /// Dragged or resized: kind, x, y, width, height (desktop pixels).
    Moved(WidgetKind, i32, i32, i32, i32),
    Media(media::Cmd),
    /// Open an app or a folder from the shortcuts widget.
    Open(String),
    /// The notes text, after each change.
    Note(String),
    ToggleLock,
    /// Draw the widgets again (calendar month changed, notes edited, ...).
    Refresh,
}

#[derive(Clone, Debug)]
enum Btn {
    Media(media::Cmd),
    Open(String),
    Month(i32),
}

#[derive(Clone, Copy)]
struct Drag {
    /// Pointer offset inside the window when the drag began.
    dx: i32,
    dy: i32,
    resize: bool,
    moved: bool,
}

struct WinState {
    kind: WidgetKind,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    buttons: Vec<(i32, i32, i32, i32, Btn)>,
    drag: Option<Drag>,
    shown: bool,
}

thread_local! {
    static QUEUE: RefCell<VecDeque<DeskEv>> = const { RefCell::new(VecDeque::new()) };
    static WINS: RefCell<HashMap<isize, WinState>> = RefCell::new(HashMap::new());
    static LOCKED: RefCell<bool> = const { RefCell::new(false) };
    static NOTE: RefCell<String> = const { RefCell::new(String::new()) };
    static NOTE_EDITING: RefCell<bool> = const { RefCell::new(false) };
    static CAL_OFFSET: RefCell<i32> = const { RefCell::new(0) };
    static PHOTO: RefCell<Option<(String, Option<Pixels>)>> = const { RefCell::new(None) };
}

fn push(e: DeskEv) {
    QUEUE.with_borrow_mut(|q| q.push_back(e));
    // Wake the main loop, as in win.rs.
    unsafe {
        let _ = PostThreadMessageW(windows::Win32::System::Threading::GetCurrentThreadId(), WM_NULL, WPARAM(0), LPARAM(0));
    }
}
pub fn next() -> Option<DeskEv> {
    QUEUE.with_borrow_mut(|q| q.pop_front())
}

const CLASS: PCWSTR = w!("SmoothDeskWidget");
const RADIUS: i32 = 18;
const GRIP: i32 = 20;

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let me = id(h);
        let (x, y) = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
        match m {
            WM_MOUSEACTIVATE => {
                let notes = WINS.with_borrow(|wins| wins.get(&me).is_some_and(|s| s.kind == WidgetKind::Notes));
                // Only the notes widget takes the keyboard, and only on a click.
                return LRESULT(if notes { MA_ACTIVATE as isize } else { MA_NOACTIVATE as isize });
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let mut act = None;
                WINS.with_borrow_mut(|wins| {
                    if let Some(s) = wins.get_mut(&me) {
                        if let Some((_, _, _, _, b)) = s.buttons.iter().find(|(bx, by, bw, bh, _)| x >= *bx && x < bx + bw && y >= *by && y < by + bh) {
                            act = Some(b.clone());
                            return;
                        }
                        if !LOCKED.with_borrow(|v| *v) {
                            let resize = x >= s.w - GRIP && y >= s.h - GRIP;
                            s.drag = Some(Drag { dx: x, dy: y, resize, moved: false });
                            SetCapture(h);
                        }
                        if s.kind == WidgetKind::Notes {
                            NOTE_EDITING.with_borrow_mut(|v| *v = true);
                            let _ = SetFocus(Some(h));
                        }
                    }
                });
                match act {
                    Some(Btn::Media(cmd)) => push(DeskEv::Media(cmd)),
                    Some(Btn::Open(path)) => push(DeskEv::Open(path)),
                    Some(Btn::Month(by)) => {
                        CAL_OFFSET.with_borrow_mut(|v| *v = (*v + by).clamp(-120, 120));
                        push(DeskEv::Refresh);
                    }
                    None => {}
                }
            }
            WM_MOUSEMOVE => {
                let mut moved = None;
                WINS.with_borrow_mut(|wins| {
                    if let Some(s) = wins.get_mut(&me) {
                        if let Some(d) = &mut s.drag {
                            let mut p = POINT { x, y };
                            let _ = ClientToScreen(h, &mut p);
                            if d.resize {
                                let (nw, nh) = ((x + 4).clamp(150, 900), (y + 4).clamp(90, 900));
                                if (nw, nh) != (s.w, s.h) {
                                    (s.w, s.h) = (nw, nh);
                                    d.moved = true;
                                    moved = Some((s.kind, s.x, s.y, s.w, s.h));
                                }
                            } else {
                                let (nx, ny) = (p.x - d.dx, p.y - d.dy);
                                if (nx, ny) != (s.x, s.y) {
                                    (s.x, s.y) = (nx, ny);
                                    d.moved = true;
                                    moved = Some((s.kind, s.x, s.y, s.w, s.h));
                                }
                            }
                        }
                    }
                });
                if let Some((_, nx, ny, nw, nh)) = moved {
                    place(h, nx, ny, nw, nh, false);
                    push(DeskEv::Refresh);
                }
            }
            WM_LBUTTONUP => {
                let done = WINS.with_borrow_mut(|wins| {
                    wins.get_mut(&me).and_then(|s| s.drag.take().filter(|d| d.moved).map(|_| (s.kind, s.x, s.y, s.w, s.h)))
                });
                let _ = ReleaseCapture();
                if let Some((kind, x, y, w, h)) = done {
                    push(DeskEv::Moved(kind, x, y, w, h));
                }
            }
            WM_RBUTTONDOWN => push(DeskEv::ToggleLock),
            WM_CAPTURECHANGED => {
                WINS.with_borrow_mut(|wins| {
                    if let Some(s) = wins.get_mut(&me) {
                        s.drag = None;
                    }
                });
            }
            WM_CHAR => {
                let notes = WINS.with_borrow(|wins| wins.get(&me).is_some_and(|s| s.kind == WidgetKind::Notes));
                if notes {
                    let c = w.0 as u16;
                    let mut changed = false;
                    NOTE.with_borrow_mut(|t| match c {
                        0x08 => changed = t.pop().is_some(),
                        0x0d => {
                            t.push('\n');
                            changed = true;
                        }
                        0x1b => {}
                        _ => {
                            if let Some(ch) = char::from_u32(c as u32).filter(|ch| !ch.is_control()) {
                                if t.chars().count() < 4000 {
                                    t.push(ch);
                                    changed = true;
                                }
                            }
                        }
                    });
                    if c == 0x1b {
                        NOTE_EDITING.with_borrow_mut(|v| *v = false);
                        let _ = SetFocus(None);
                    } else if changed {
                        push(DeskEv::Note(NOTE.with_borrow(|t| t.clone())));
                        push(DeskEv::Refresh);
                    }
                }
            }
            WM_KILLFOCUS => NOTE_EDITING.with_borrow_mut(|v| *v = false),
            WM_SETCURSOR => {
                let corner = WINS.with_borrow(|wins| {
                    wins.get(&me).is_some_and(|s| {
                        let mut p = POINT::default();
                        let _ = GetCursorPos(&mut p);
                        let _ = ScreenToClient(h, &mut p);
                        p.x >= s.w - GRIP && p.y >= s.h - GRIP
                    })
                });
                let locked = LOCKED.with_borrow(|v| *v);
                if let Ok(c) = LoadCursorW(None, if corner && !locked { IDC_SIZENWSE } else { IDC_ARROW }) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_SYSCOMMAND | WM_CLOSE => return LRESULT(0),
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}


/// Place a widget on the desktop: behind the foreground app window, but
/// never behind the desktop itself. `HWND_BOTTOM` (sw.4) put the widgets
/// under Progman/WorkerW, i.e. behind the wallpaper, so they were invisible
/// even though they existed and were enabled. Instead: when a normal app
/// window is in front, slot the widget directly below it; when the desktop
/// (or one of our own windows) is in front, leave the z-order alone, which
/// keeps the widget above the wallpaper and the icons, like Rainmeter.
unsafe fn place(h: HWND, x: i32, y: i32, w: i32, hgt: i32, show: bool) {
    unsafe {
        let mut flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        if show {
            flags |= SWP_SHOWWINDOW;
        }
        let fg = GetForegroundWindow();
        let mut below = None;
        if !fg.is_invalid() && fg != h && IsWindowVisible(fg).as_bool() {
            let mut pid = 0;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            let mut name = [0u16; 64];
            let n = GetClassNameW(fg, &mut name) as usize;
            let class = String::from_utf16_lossy(&name[..n]);
            let shell = matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd");
            if !shell && pid != windows::Win32::System::Threading::GetCurrentProcessId() {
                below = Some(fg);
            }
        }
        match below {
            Some(fg) => {
                let _ = SetWindowPos(h, Some(fg), x, y, w, hgt, flags);
            }
            None => {
                let _ = SetWindowPos(h, None, x, y, w, hgt, flags | SWP_NOZORDER);
            }
        }
    }
}

/// Keep a widget reachable: if its saved rectangle touches no part of the
/// virtual screen (monitor unplugged, config edited by hand), bring it back
/// to the top-left of the primary screen instead of leaving it lost.
fn reachable(kind: WidgetKind, x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    let (vx, vy, vw, vh) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    if vw <= 0 || vh <= 0 {
        return (x, y);
    }
    let i = WidgetKind::ALL.iter().position(|k| *k == kind).unwrap_or(0) as i32;
    smooth_core::widgets::bring_into_view(x, y, w, h, (vx, vy, vx + vw, vy + vh), (24 + (i % 3) * 292, 24 + (i / 3) * 220))
}

pub struct Desk {
    registered: bool,
    handles: HashMap<WidgetKind, isize>,
}
impl Default for Desk {
    fn default() -> Self {
        Self { registered: false, handles: HashMap::new() }
    }
}

impl Desk {
    fn register(&mut self) {
        if self.registered {
            return;
        }
        unsafe {
            if let Ok(hi) = GetModuleHandleW(None) {
                let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
                self.registered = RegisterClassW(&wc) != 0;
            }
        }
    }
    fn window(&mut self, kind: WidgetKind, x: i32, y: i32, w: i32, h: i32) -> Option<isize> {
        if let Some(handle) = self.handles.get(&kind) {
            return Some(*handle);
        }
        self.register();
        if !self.registered {
            return None;
        }
        unsafe {
            let hi = GetModuleHandleW(None).ok()?;
            let handle = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                w!(""),
                WS_POPUP,
                x,
                y,
                w,
                h,
                None,
                None,
                Some(hi.into()),
                None,
            )
            .ok()?;
            // Not a full-screen app, and "show desktop" leaves it alone.
            let on = BOOL(1);
            let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(handle, windows::Win32::Graphics::Dwm::DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
            let me = id(handle);
            WINS.with_borrow_mut(|wins| {
                wins.insert(me, WinState { kind, x, y, w, h, buttons: vec![], drag: None, shown: false });
            });
            self.handles.insert(kind, me);
            Some(me)
        }
    }
    /// Show, hide, move and repaint the widgets from the current state.
    /// `covered`: screens where something is full screen.
    pub fn sync(&mut self, st: &State, covered: &[isize], visible: bool) {
        let cfg = &st.cfg.widgets;
        LOCKED.with_borrow_mut(|v| *v = cfg.locked);
        if !NOTE_EDITING.with_borrow(|v| *v) {
            NOTE.with_borrow_mut(|t| *t = cfg.note_text.clone());
        }
        for kind in WidgetKind::ALL.iter().copied() {
            let want = cfg.get(kind);
            let monitor = smooth_platform::util::monitor_at(want.x + want.w / 2, want.y + want.h / 2);
            let hidden_full = st.cfg.bar.hide_fullscreen && covered.contains(&monitor);
            let show = visible && want.enabled && !hidden_full;
            if !show {
                if let Some(handle) = self.handles.get(&kind) {
                    let was = WINS.with_borrow_mut(|wins| wins.get_mut(handle).map(|s| std::mem::replace(&mut s.shown, false)).unwrap_or(false));
                    if was {
                        unsafe {
                            let _ = ShowWindow(hwnd(*handle), SW_HIDE);
                        }
                    }
                }
                continue;
            }
            let Some(handle) = self.window(kind, want.x, want.y, want.w, want.h) else { continue };
            // Follow the config unless the user is dragging this one right now.
            let (x, y, w, h) = WINS.with_borrow_mut(|wins| {
                let s = wins.get_mut(&handle).unwrap();
                if s.drag.is_none() {
                    (s.x, s.y, s.w, s.h) = (want.x, want.y, want.w, want.h);
                }
                s.shown = true;
                (s.x, s.y, s.w, s.h)
            });
            let (x, y) = reachable(kind, x, y, w, h);
            unsafe {
                place(hwnd(handle), x, y, w, h, true);
            }
            draw(st, kind, handle, w, h);
        }
    }
    pub fn destroy_all(&mut self) {
        for (_, handle) in self.handles.drain() {
            unsafe {
                let _ = DestroyWindow(hwnd(handle));
            }
            WINS.with_borrow_mut(|wins| {
                wins.remove(&handle);
            });
        }
    }
}

// Drawing. One memory bitmap per widget, painted with GDI text and shapes,
// then given its rounded corners and its transparency pixel by pixel.

fn colorref(c: Color) -> COLORREF {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    COLORREF(q(c.r) | q(c.g) << 8 | q(c.b) << 16)
}

struct Canvas {
    dc: HDC,
    w: i32,
    h: i32,
    scale: f32,
}
impl Canvas {
    fn font(&self, size: f32, weight: i32, family: &str) -> HFONT {
        let name: Vec<u16> = family.encode_utf16().chain([0]).collect();
        unsafe {
            CreateFontW(
                -(size * self.scale).round() as i32,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                PCWSTR(name.as_ptr()),
            )
        }
    }
    /// One line of text in a box. `align`: 0 left, 1 centre, 2 right.
    fn text(&self, s: &str, x: i32, y: i32, w: i32, h: i32, size: f32, weight: i32, c: Color, align: u32) {
        self.text_font(s, x, y, w, h, size, weight, c, align, "Segoe UI");
    }
    fn text_font(&self, s: &str, x: i32, y: i32, w: i32, h: i32, size: f32, weight: i32, c: Color, align: u32, family: &str) {
        if s.is_empty() || w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            let font = self.font(size, weight, family);
            let old = SelectObject(self.dc, font.into());
            SetTextColor(self.dc, colorref(c));
            let mut text: Vec<u16> = s.encode_utf16().collect();
            let mut r = RECT { left: x, top: y, right: x + w, bottom: y + h };
            let flags = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX | match align {
                1 => DT_CENTER,
                2 => DT_RIGHT,
                _ => DT_LEFT,
            };
            DrawTextW(self.dc, &mut text, &mut r, flags);
            SelectObject(self.dc, old);
            let _ = DeleteObject(font.into());
        }
    }
    /// Wrapped text, top aligned. Returns the height used.
    fn para(&self, s: &str, x: i32, y: i32, w: i32, h: i32, size: f32, c: Color) -> i32 {
        if w <= 0 || h <= 0 {
            return 0;
        }
        unsafe {
            let font = self.font(size, 400, "Segoe UI");
            let old = SelectObject(self.dc, font.into());
            SetTextColor(self.dc, colorref(c));
            let mut text: Vec<u16> = s.encode_utf16().collect();
            let mut r = RECT { left: x, top: y, right: x + w, bottom: y + h };
            let used = DrawTextW(self.dc, &mut text, &mut r, DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL);
            SelectObject(self.dc, old);
            let _ = DeleteObject(font.into());
            used
        }
    }
    fn fill(&self, x: i32, y: i32, w: i32, h: i32, radius: i32, c: Color) {
        if w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            let brush = CreateSolidBrush(colorref(c));
            let pen = CreatePen(PS_SOLID, 1, colorref(c));
            let (ob, op) = (SelectObject(self.dc, brush.into()), SelectObject(self.dc, pen.into()));
            if radius > 0 {
                let _ = RoundRect(self.dc, x, y, x + w, y + h, radius * 2, radius * 2);
            } else {
                let _ = Rectangle(self.dc, x, y, x + w, y + h);
            }
            SelectObject(self.dc, ob);
            SelectObject(self.dc, op);
            let _ = DeleteObject(brush.into());
            let _ = DeleteObject(pen.into());
        }
    }
    fn ring(&self, x: i32, y: i32, w: i32, h: i32, radius: i32, c: Color) {
        unsafe {
            let pen = CreatePen(PS_SOLID, 1, colorref(c));
            let op = SelectObject(self.dc, pen.into());
            let ob = SelectObject(self.dc, GetStockObject(NULL_BRUSH));
            let _ = RoundRect(self.dc, x, y, x + w, y + h, radius * 2, radius * 2);
            SelectObject(self.dc, ob);
            SelectObject(self.dc, op);
            let _ = DeleteObject(pen.into());
        }
    }
    fn circle(&self, cx: i32, cy: i32, r: i32, c: Color) {
        unsafe {
            let brush = CreateSolidBrush(colorref(c));
            let pen = CreatePen(PS_SOLID, 1, colorref(c));
            let (ob, op) = (SelectObject(self.dc, brush.into()), SelectObject(self.dc, pen.into()));
            let _ = Ellipse(self.dc, cx - r, cy - r, cx + r, cy + r);
            SelectObject(self.dc, ob);
            SelectObject(self.dc, op);
            let _ = DeleteObject(brush.into());
            let _ = DeleteObject(pen.into());
        }
    }
    /// A labelled share bar: name, track, value.
    fn gauge(&self, label: &str, frac: f32, value: &str, x: i32, y: i32, w: i32, pal: &smooth_core::color::Palette) {
        let s = self.scale;
        self.text(label, x, y, (70.0 * s) as i32, (20.0 * s) as i32, 12.0, 600, pal.dim, 0);
        self.text(value, x + w - (90.0 * s) as i32, y, (90.0 * s) as i32, (20.0 * s) as i32, 12.0, 400, pal.text, 2);
        let (tx, tw) = (x + (74.0 * s) as i32, w - (168.0 * s) as i32);
        if tw > 20 {
            let th = (6.0 * s).max(4.0) as i32;
            let ty = y + (7.0 * s) as i32;
            self.fill(tx, ty, tw, th, th / 2, pal.track);
            let fw = ((tw as f32 * frac.clamp(0.0, 1.0)) as i32).max(if frac > 0.0 { th } else { 0 });
            if fw > 0 {
                self.fill(tx, ty, fw, th, th / 2, if frac > 0.9 { pal.bad } else if frac > 0.75 { pal.warn } else { pal.accent });
            }
        }
    }
    /// A picture, cropped to fill the box.
    fn picture(&self, p: &Pixels, x: i32, y: i32, w: i32, h: i32) {
        if p.w == 0 || p.h == 0 || w <= 0 || h <= 0 {
            return;
        }
        // Source rectangle with the box's shape, from the middle.
        let (sw, sh) = (p.w as i32, p.h as i32);
        let (mut cw, mut ch) = (sw, sh);
        if sw * h > sh * w {
            cw = (sh * w / h).max(1);
        } else {
            ch = (sw * h / w).max(1);
        }
        let (cx, cy) = ((sw - cw) / 2, (sh - ch) / 2);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: sw,
                biHeight: -sh,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            SetStretchBltMode(self.dc, HALFTONE);
            StretchDIBits(
                self.dc,
                x,
                y,
                w,
                h,
                cx,
                cy,
                cw,
                ch,
                Some(p.bgra.as_ptr() as *const _),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
    }
}

fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
fn sky_name(s: Sky) -> &'static str {
    match s {
        Sky::Clear => tr("Clear"),
        Sky::Partly => tr("Partly cloudy"),
        Sky::Cloudy => tr("Cloudy"),
        Sky::Fog => tr("Fog"),
        Sky::Rain => tr("Rain"),
        Sky::Snow => tr("Snow"),
        Sky::Storm => tr("Storm"),
    }
}
fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
fn title_of(kind: WidgetKind) -> &'static str {
    match kind {
        WidgetKind::Clock => tr("Clock"),
        WidgetKind::Weather => tr("Weather"),
        WidgetKind::Calendar => tr("Calendar"),
        WidgetKind::Notes => tr("Notes"),
        WidgetKind::Pc => tr("This PC"),
        WidgetKind::Music => tr("Music"),
        WidgetKind::Shortcuts => tr("Shortcuts"),
        WidgetKind::Photo => tr("Photo"),
    }
}

fn draw(st: &State, kind: WidgetKind, handle: isize, w: i32, h: i32) {
    let pal = &st.pal;
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let Ok(bmp) = bmp else {
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            return;
        };
        let old = SelectObject(dc, bmp.into());
        SetBkMode(dc, TRANSPARENT);
        // The glass itself: the palette's solid colour, like the bar's fallback.
        let px = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
        let bg = pal.solid;
        let (br, bgc, bb) = ((bg.r * 255.0) as u8, (bg.g * 255.0) as u8, (bg.b * 255.0) as u8);
        for p in px.as_chunks_mut::<4>().0 {
            *p = [bb, bgc, br, 255];
        }
        let scale = (GetDpiForWindow(hwnd(handle)) as f32 / 96.0).clamp(0.75, 3.0);
        let cv = Canvas { dc, w, h, scale };
        let mut buttons: Vec<(i32, i32, i32, i32, Btn)> = vec![];
        content(st, kind, &cv, &mut buttons);
        cv.ring(0, 0, w, h, RADIUS, pal.rim);
        if !st.cfg.widgets.locked {
            // The resize grip, bottom right.
            for i in 0..3 {
                let o = 6 + i * 5;
                cv.circle(w - o, h - 6, 1, pal.faint);
                cv.circle(w - 6, h - o, 1, pal.faint);
            }
        }
        // Rounded corners and transparency, premultiplied for the compositor.
        let alpha = (st.cfg.widgets.opacity.clamp(0.35, 1.0) * 255.0).round() as u32;
        let r = RADIUS as f32;
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let cx = fx.clamp(r, w as f32 - r);
                let cy = fy.clamp(r, h as f32 - r);
                let inside = (fx - cx).powi(2) + (fy - cy).powi(2) <= r * r;
                let i = ((y * w + x) * 4) as usize;
                if inside {
                    for k in 0..3 {
                        px[i + k] = (px[i + k] as u32 * alpha / 255) as u8;
                    }
                    px[i + 3] = alpha as u8;
                } else {
                    px[i..i + 4].fill(0);
                }
            }
        }
        WINS.with_borrow_mut(|wins| {
            if let Some(s) = wins.get_mut(&handle) {
                s.buttons = buttons;
            }
        });
        let (mut at, mut size, mut from) = (POINT { x: 0, y: 0 }, SIZE { cx: w, cy: h }, POINT { x: 0, y: 0 });
        if let Some(s) = WINS.with_borrow(|wins| wins.get(&handle).map(|s| (s.x, s.y))) {
            at = POINT { x: s.0, y: s.1 };
        }
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let _ = UpdateLayeredWindow(hwnd(handle), Some(screen), Some(&mut at), Some(&mut size), Some(dc), Some(&mut from), COLORREF(0), Some(&blend), ULW_ALPHA);
        SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
    }
}

fn content(st: &State, kind: WidgetKind, cv: &Canvas, buttons: &mut Vec<(i32, i32, i32, i32, Btn)>) {
    let pal = &st.pal;
    let s = cv.scale;
    let pad = (16.0 * s) as i32;
    let (w, h) = (cv.w, cv.h);
    let inner = w - pad * 2;
    // Small title, except where the content speaks for itself.
    let mut top = pad;
    if !matches!(kind, WidgetKind::Clock | WidgetKind::Photo) {
        cv.text(&title_of(kind).to_uppercase(), pad, top - (4.0 * s) as i32, inner, (18.0 * s) as i32, 10.5, 700, pal.faint, 0);
        top += (22.0 * s) as i32;
    }
    match kind {
        WidgetKind::Clock => {
            let secs = st.now.rem_euclid(86_400);
            let big = clock(minutes(st.now), st.h24());
            cv.text(&big, pad, pad, inner, (h as f32 * 0.52) as i32, 44.0, 600, pal.text, 0);
            let date = capital(&long_date(Date::of(st.now)));
            cv.text(&date, pad, h - pad - (34.0 * s) as i32, inner, (22.0 * s) as i32, 14.0, 400, pal.dim, 0);
            // Seconds as a thin progress line.
            let y = h - pad - (6.0 * s) as i32;
            cv.fill(pad, y, inner, (3.0 * s).max(2.0) as i32, 2, pal.track);
            cv.fill(pad, y, (inner as f32 * (secs % 60) as f32 / 60.0) as i32, (3.0 * s).max(2.0) as i32, 2, pal.accent);
        }
        WidgetKind::Weather => match (&st.cfg.weather.town, &st.weather) {
            (None, _) => {
                cv.para(tr("Choose a town in Settings → Weather and accounts, and the weather will live here."), pad, top, inner, h - top - pad, 13.0, pal.dim);
            }
            (Some(town), None) => {
                cv.text(&town.name, pad, top, inner, (24.0 * s) as i32, 16.0, 600, pal.text, 0);
                cv.para(tr("Waiting for the weather…"), pad, top + (30.0 * s) as i32, inner, (40.0 * s) as i32, 13.0, pal.dim);
            }
            (Some(town), Some(wth)) => {
                cv.text_font(sky_glyph(wth.sky, wth.day), pad, top, (52.0 * s) as i32, (52.0 * s) as i32, 34.0, 400, pal.text, 0, "Segoe UI Emoji");
                cv.text(&degrees(st, wth.temp), pad + (56.0 * s) as i32, top, inner - (56.0 * s) as i32, (52.0 * s) as i32, 36.0, 600, pal.text, 0);
                let line = format!("{} · {}", town.name, sky_name(wth.sky));
                cv.text(&line, pad, top + (56.0 * s) as i32, inner, (20.0 * s) as i32, 13.0, 400, pal.dim, 0);
                if let Some(day) = wth.days.first() {
                    let line = format!("{} {} / {} · {} {}%", tr("Today"), degrees(st, day.1), degrees(st, day.2), tr("rain"), wth.hours.first().map_or(0, |x| x.3.round() as i32));
                    cv.text(&line, pad, top + (78.0 * s) as i32, inner, (20.0 * s) as i32, 12.5, 400, pal.faint, 0);
                }
            }
        },
        WidgetKind::Calendar => {
            let offset = CAL_OFFSET.with_borrow(|v| *v);
            let shown = st.today().add_months(offset);
            let head_y = top;
            cv.text(&capital(&month_year(shown)), pad, head_y, inner - (56.0 * s) as i32, (22.0 * s) as i32, 15.0, 600, pal.text, 0);
            for (i, (glyph, by)) in [("‹", -1), ("›", 1)].into_iter().enumerate() {
                let bx = w - pad - ((1 - i) as f32 * 28.0 * s) as i32 - (24.0 * s) as i32;
                let bw = (24.0 * s) as i32;
                cv.fill(bx, head_y, bw, (22.0 * s) as i32, (7.0 * s) as i32, pal.card);
                cv.text(glyph, bx, head_y - (2.0 * s) as i32, bw, (24.0 * s) as i32, 16.0, 600, pal.text, 1);
                buttons.push((bx, head_y, bw, (22.0 * s) as i32, Btn::Month(by)));
            }
            let monday = st.cfg.general.week_starts_monday;
            let grid_top = top + (28.0 * s) as i32;
            let cell_w = inner / 7;
            let rows_h = (h - grid_top - pad - (24.0 * s) as i32).max(60);
            let cell_h = (rows_h / 7).max(14);
            for i in 0..7 {
                let day = if monday { i } else { (i + 6) % 7 };
                let name: String = weekday_short(day).chars().take(2).collect();
                cv.text(&name, pad + i as i32 * cell_w, grid_top, cell_w, cell_h, 10.5, 600, pal.faint, 1);
            }
            let today = st.today();
            for (i, cell) in month_cells(shown.y, shown.m, monday).into_iter().enumerate() {
                let Some(d) = cell else { continue };
                let (cx, cy) = (pad + (i % 7) as i32 * cell_w, grid_top + (1 + i / 7) as i32 * cell_h);
                let is_today = offset == 0 && d == today.d;
                if is_today {
                    cv.fill(cx + 2, cy + 1, cell_w - 4, cell_h - 2, (cell_h / 2).min(10), pal.accent);
                }
                cv.text(&d.to_string(), cx, cy, cell_w, cell_h, 12.5, if is_today { 700 } else { 400 }, if is_today { pal.on_accent } else { pal.text }, 1);
            }
            // The next thing today, from the calendars already read.
            let agenda = st.agenda(today);
            if let Some((start, _, title, _, _)) = agenda.iter().find(|e| e.0 >= st.now - 3600).or_else(|| agenda.first()) {
                let line = format!("{} · {}", clock(minutes(*start), st.h24()), title);
                cv.text(&line, pad, h - pad - (20.0 * s) as i32, inner, (20.0 * s) as i32, 12.0, 400, pal.dim, 0);
            }
        }
        WidgetKind::Notes => {
            let text = NOTE.with_borrow(|t| t.clone());
            let editing = NOTE_EDITING.with_borrow(|v| *v);
            if text.is_empty() {
                cv.para(tr("Click and write. It stays on this PC."), pad, top, inner, h - top - pad, 13.0, pal.faint);
            } else {
                let shown = if editing { format!("{text}▏") } else { text };
                cv.para(&shown, pad, top, inner, h - top - pad, 13.5, pal.text);
            }
        }
        WidgetKind::Pc => {
            let stats = &st.stats;
            let row = (26.0 * s) as i32;
            let mut y = top;
            cv.gauge(tr("Processor"), stats.cpu, &format!("{}%", (stats.cpu * 100.0).round() as i32), pad, y, inner, pal);
            y += row;
            let mem = if stats.mem_total > 0 { stats.mem_used as f32 / stats.mem_total as f32 } else { 0.0 };
            cv.gauge(tr("Memory"), mem, &format!("{} / {}", bytes(stats.mem_used), bytes(stats.mem_total)), pad, y, inner, pal);
            y += row;
            if let Some(disk) = stats.disks.first() {
                let used = disk.total.saturating_sub(disk.free);
                let frac = if disk.total > 0 { used as f32 / disk.total as f32 } else { 0.0 };
                let label = format!("{}:", disk.letter);
                cv.gauge(&label, frac, &format!("{} {}", bytes(disk.free), tr("free")), pad, y, inner, pal);
                y += row;
            }
            match st.battery {
                Some(b) => {
                    let value = if b.charging { format!("{}% ⚡", b.percent) } else { format!("{}%", b.percent) };
                    cv.gauge(tr("Battery"), b.percent as f32 / 100.0, &value, pad, y, inner, pal);
                }
                None => {
                    cv.text(tr("No battery"), pad, y, inner, (20.0 * s) as i32, 12.0, 400, pal.faint, 0);
                }
            }
        }
        WidgetKind::Music => match &st.track {
            None => {
                cv.para(tr("Nothing is playing. Start some music and it will show here."), pad, top, inner, h - top - pad, 13.0, pal.dim);
            }
            Some(track) => {
                let mut x = pad;
                if let Some(cover) = &track.cover {
                    let size = (56.0 * s) as i32;
                    cv.picture(cover, pad, top, size, size);
                    x += size + (12.0 * s) as i32;
                }
                cv.text(&track.title, x, top, w - pad - x, (24.0 * s) as i32, 15.0, 600, pal.text, 0);
                cv.text(&track.artist, x, top + (26.0 * s) as i32, w - pad - x, (20.0 * s) as i32, 12.5, 400, pal.dim, 0);
                if track.duration > 0.0 {
                    let y = top + (54.0 * s) as i32;
                    cv.fill(pad, y, inner, (4.0 * s).max(3.0) as i32, 2, pal.track);
                    cv.fill(pad, y, (inner as f32 * (track.now() / track.duration) as f32) as i32, (4.0 * s).max(3.0) as i32, 2, pal.accent);
                }
                let by = h - pad - (36.0 * s) as i32;
                let bw = (44.0 * s) as i32;
                let start = (w - bw * 3 - (16.0 * s) as i32) / 2;
                for (i, (glyph, cmd, on)) in [
                    ("⏮", media::Cmd::Prev, track.can_prev),
                    (if track.playing { "⏸" } else { "▶" }, media::Cmd::Toggle, true),
                    ("⏭", media::Cmd::Next, track.can_next),
                ]
                .into_iter()
                .enumerate()
                {
                    let bx = start + i as i32 * (bw + (8.0 * s) as i32);
                    cv.fill(bx, by, bw, (36.0 * s) as i32, (10.0 * s) as i32, if i == 1 { pal.accent } else { pal.card });
                    let col = if i == 1 { pal.on_accent } else if on { pal.text } else { pal.faint };
                    cv.text_font(glyph, bx, by, bw, (36.0 * s) as i32, 15.0, 400, col, 1, "Segoe UI Symbol");
                    if on {
                        buttons.push((bx, by, bw, (36.0 * s) as i32, Btn::Media(cmd)));
                    }
                }
            }
        },
        WidgetKind::Shortcuts => {
            let paths = &st.cfg.widgets.shortcut_paths;
            if paths.is_empty() {
                cv.para(tr("Add apps or folders in Settings → Widgets, and they will open from here."), pad, top, inner, h - top - pad, 13.0, pal.dim);
            } else {
                let row = (34.0 * s) as i32;
                let mut y = top;
                for path in paths {
                    if y + row > h - pad + 4 {
                        break;
                    }
                    cv.fill(pad, y, inner, row - (6.0 * s) as i32, (9.0 * s) as i32, pal.card);
                    let name = smooth_platform::util::file_stem(path);
                    cv.text(&format!("▸ {name}"), pad + (12.0 * s) as i32, y, inner - (24.0 * s) as i32, row - (6.0 * s) as i32, 13.0, 500, pal.text, 0);
                    buttons.push((pad, y, inner, row - (6.0 * s) as i32, Btn::Open(path.clone())));
                    y += row;
                }
            }
        }
        WidgetKind::Photo => {
            let path = st.cfg.widgets.photo_path.clone();
            if path.is_empty() {
                cv.text(&title_of(kind).to_uppercase(), pad, pad - (4.0 * s) as i32, inner, (18.0 * s) as i32, 10.5, 700, pal.faint, 0);
                cv.para(tr("Choose a picture in Settings → Widgets."), pad, pad + (22.0 * s) as i32, inner, h - pad * 2 - (22.0 * s) as i32, 13.0, pal.dim);
            } else {
                let picture = PHOTO.with_borrow_mut(|cache| {
                    if cache.as_ref().is_none_or(|(p, _)| *p != path) {
                        *cache = Some((path.clone(), image::load(&path, 900).ok()));
                    }
                    cache.as_ref().and_then(|(_, p)| p.clone())
                });
                match picture {
                    Some(p) => cv.picture(&p, 0, 0, w, h),
                    None => {
                        cv.para(tr("That picture could not be read. Check the path in Settings → Widgets."), pad, pad, inner, h - pad * 2, 13.0, pal.dim);
                    }
                }
            }
        }
    }
}
