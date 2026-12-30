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
use smooth_core::widgets::{bytes, clock_label, forecast_line, month_cells, parse_tint, snap, WidgetKind, NOTE_COLORS};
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
    /// Hide this widget (right-click menu).
    Hide(WidgetKind),
    /// Back to its default place and size (right-click menu).
    Reset(WidgetKind),
    /// Show another note / add one / cycle its colour.
    NoteNav(i32),
    AddNote,
    NoteColor,
    /// Master volume change, -1..=1.
    Volume(f32),
    /// Draw the widgets again (calendar month changed, notes edited, ...).
    Refresh,
    /// Pause or resume the timer, from the top pill.
    TimerPause,
}

#[derive(Clone, Debug)]
enum Btn {
    Media(media::Cmd),
    Open(String),
    Month(i32),
    /// Progress bar: x, width, duration seconds.
    SeekBar(i32, i32, f64),
    Volume(f32),
    NoteNav(i32),
    AddNote,
    NoteColor,
    TimerPause,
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
    static SNAP: RefCell<bool> = const { RefCell::new(true) };
    static HISTORY: RefCell<VecDeque<(f32, f32)>> = const { RefCell::new(VecDeque::new()) };
    static ICONS: RefCell<HashMap<String, Option<Pixels>>> = RefCell::new(HashMap::new());
    /// Blurred wallpaper for the glass: monitor rect, blur bucket, picture.
    static GLASS: RefCell<Option<((i32, i32, i32, i32), i32, std::time::Instant, Pixels)>> = const { RefCell::new(None) };
    static FOLDER: RefCell<Option<(String, Vec<String>)>> = const { RefCell::new(None) };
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
                    Some(Btn::SeekBar(bx, bw, dur)) => {
                        let frac = ((x - bx) as f64 / bw.max(1) as f64).clamp(0.0, 1.0);
                        push(DeskEv::Media(media::Cmd::Seek(frac * dur)));
                    }
                    Some(Btn::Volume(d)) => push(DeskEv::Volume(d)),
                    Some(Btn::NoteNav(d)) => push(DeskEv::NoteNav(d)),
                    Some(Btn::AddNote) => push(DeskEv::AddNote),
                    Some(Btn::NoteColor) => push(DeskEv::NoteColor),
                    Some(Btn::Month(by)) => {
                        CAL_OFFSET.with_borrow_mut(|v| *v = (*v + by).clamp(-120, 120));
                        push(DeskEv::Refresh);
                    }
                    Some(Btn::TimerPause) => push(DeskEv::TimerPause),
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
                                let (mut nx, mut ny) = (p.x - d.dx, p.y - d.dy);
                                if SNAP.with_borrow(|v| *v) {
                                    nx = snap(nx, 24, 9);
                                    ny = snap(ny, 24, 9);
                                }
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
            WM_RBUTTONDOWN => {
                let kind = WINS.with_borrow(|wins| wins.get(&me).map(|s| s.kind));
                if let Some(kind) = kind {
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    let menu = CreatePopupMenu().unwrap_or_default();
                    if !menu.is_invalid() {
                        let locked = LOCKED.with_borrow(|v| *v);
                        let item = |id: usize, label: &str| {
                            let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
                            let _ = AppendMenuW(menu, MF_STRING, id, PCWSTR(wide.as_ptr()));
                        };
                        item(1, if locked { tr("Unlock positions") } else { tr("Lock positions") });
                        item(2, tr("Hide this widget"));
                        item(3, tr("Reset place and size"));
                        let _ = SetForegroundWindow(h);
                        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, Some(0), h, None).0;
                        let _ = DestroyMenu(menu);
                        match picked {
                            1 => push(DeskEv::ToggleLock),
                            2 => push(DeskEv::Hide(kind)),
                            3 => push(DeskEv::Reset(kind)),
                            _ => {}
                        }
                    }
                }
            }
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
    top: Option<isize>,
    top_registered: bool,
    /// Smooth Windows build: the action display window, and whether it is
    /// on screen right now (so hiding it is not repeated every repaint).
    osd: Option<isize>,
    osd_registered: bool,
    osd_shown: bool,
}
impl Default for Desk {
    fn default() -> Self {
        Self { registered: false, handles: HashMap::new(), top: None, top_registered: false, osd: None, osd_registered: false, osd_shown: false }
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
        SNAP.with_borrow_mut(|v| *v = cfg.snap);
        if !NOTE_EDITING.with_borrow(|v| *v) {
            let current = cfg.notes_list.get(cfg.note_index).map(|n| n.text.clone()).unwrap_or_else(|| cfg.note_text.clone());
            NOTE.with_borrow_mut(|t| *t = current);
        }
        if cfg.pc.enabled {
            let mem = if st.stats.mem_total > 0 { st.stats.mem_used as f32 / st.stats.mem_total as f32 } else { 0.0 };
            HISTORY.with_borrow_mut(|hist| {
                if hist.back().is_none_or(|last| (last.0 - st.stats.cpu).abs() > 0.001 || (last.1 - mem).abs() > 0.001) {
                    hist.push_back((st.stats.cpu, mem));
                    while hist.len() > 60 { hist.pop_front(); }
                }
            });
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
        self.sync_top(st, covered, visible);
    }
    pub fn destroy_all(&mut self) {
        if let Some(handle) = self.osd.take() {
            unsafe { let _ = DestroyWindow(hwnd(handle)); }
            self.osd_shown = false;
        }
        if let Some(handle) = self.top.take() {
            unsafe { let _ = DestroyWindow(hwnd(handle)); }
        }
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

/// Smooth Windows build: GDI shapes have no antialiasing, so a layered
/// window is painted in two passes (see `render_layered`). The shapes pass
/// draws at `SS` times the size and is box-filtered down, which antialiases
/// every edge; the text pass then draws at the real size on the reduced
/// picture, so ClearType stays sharp instead of being blurred by the
/// reduction. Coordinates handed to a `Canvas` are always the logical
/// (window) ones, in both passes, so layout, buttons and dragging do not
/// change. One cost: anything a shape was meant to paint *over* text now
/// sits under it; no widget does that (fills come before their labels).
///
/// Alpha: GDI solid brushes, pens and text ignore `Color::a`, so a palette
/// colour such as `card` (white at 0.065 on dark glass, 0.46 on light),
/// `track`, `rim`, `line`, `dim` or `faint` used to come out solid white
/// or black. Every `Canvas` primitive therefore composites a colour with
/// alpha over the real pixels already in the bitmap — the tinted blurred
/// wallpaper, a card under a sparkline, a photo under the resize grip —
/// instead of flattening it over `pal.solid` the way the action display
/// used to. See `Canvas::with_alpha`. Opaque colours keep the plain GDI
/// path, so layout, buttons and dragging are untouched.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    Shapes,
    Text,
}
const SS: i32 = 2;

struct Canvas {
    dc: HDC,
    w: i32,
    h: i32,
    scale: f32,
    /// Coordinate multiplier of this pass: `SS` for shapes, 1 for text.
    ss: i32,
    pass: Pass,
    /// The DIB section behind `dc`, top-down BGRA, `bw`×`bh` device
    /// pixels: what alpha colours are composited over. Owned by
    /// `render_layered`, valid for the whole paint call.
    bits: *mut u8,
    bw: i32,
    bh: i32,
}
impl Canvas {
    fn q(&self, v: i32) -> i32 {
        v * self.ss
    }
    /// Draw with a colour that may carry alpha, composited over whatever
    /// is already painted under it.
    ///
    /// GDI only draws solid, so the trick is: snapshot the destination
    /// box (device pixels, callers pad it a little for pen overhang),
    /// let GDI draw the colour solid, then blend every pixel of the box
    /// back towards the snapshot by the colour's alpha:
    /// `out = a·drawn + (1-a)·before`. Pixels the drawing did not touch
    /// come out unchanged, pixels it covered fully come out as the
    /// colour over the real background at that spot, and partly covered
    /// pixels keep their coverage scaled by `a` — for a shape that
    /// coverage is the supersampling (binary at `SS`×, antialiased by
    /// the box reduction), for text it is the glyph coverage, ClearType
    /// subpixels included, since the blend is per channel. Overlapping
    /// pieces drawn inside one call (the discs of an arc or a sparkline)
    /// composite once, as a union, instead of darkening where they
    /// overlap; separate calls composite in order, over each other.
    ///
    /// Cost, only for alpha colours: one copy of the box and one pass
    /// over it. The dearest are the rim and the five shadow rings, whose
    /// box is the whole widget at `SS`×; a usual 300×200 widget copies
    /// 240k pixels six times once a second, and even a 900×900 one stays
    /// in the same few-milliseconds range as the reduction it already
    /// pays for. The alpha byte is left alone: the background is opaque
    /// and `render_layered` recomputes transparency at the end (in the
    /// luma style the brightness is the alpha, and blending over the
    /// black ground is exactly the premultiplication it wants).
    fn with_alpha<T>(&self, x: i32, y: i32, w: i32, h: i32, c: Color, draw: impl FnOnce() -> T) -> T {
        let a = c.a.clamp(0.0, 1.0);
        if a >= 0.999 || self.bits.is_null() {
            return draw();
        }
        let (x0, y0) = (x.max(0), y.max(0));
        let (x1, y1) = ((x + w).min(self.bw), (y + h).min(self.bh));
        if x1 <= x0 || y1 <= y0 {
            return draw();
        }
        let (bw, cols, rows) = (self.bw as usize, (x1 - x0) as usize, (y1 - y0) as usize);
        let mut before = vec![0u8; rows * cols * 4];
        unsafe {
            // GDI must have finished writing the DIB before it is read,
            // and again before the drawn result is blended.
            let _ = GdiFlush();
            for row in 0..rows {
                std::ptr::copy_nonoverlapping(
                    self.bits.add(((y0 as usize + row) * bw + x0 as usize) * 4),
                    before.as_mut_ptr().add(row * cols * 4),
                    cols * 4,
                );
            }
        }
        let out = draw();
        unsafe {
            let _ = GdiFlush();
            for row in 0..rows {
                let dst = self.bits.add(((y0 as usize + row) * bw + x0 as usize) * 4);
                for px in 0..cols {
                    for k in 0..3 {
                        let i = (row * cols + px) * 4 + k;
                        let drawn = *dst.add(px * 4 + k) as f32;
                        *dst.add(px * 4 + k) = (a * drawn + (1.0 - a) * before[i] as f32).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
        out
    }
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
        if self.pass != Pass::Text || s.is_empty() || w <= 0 || h <= 0 {
            return;
        }
        // `dim`/`faint` text composites over the glass (or card, or
        // photo) actually under the glyphs, not solid white/black.
        self.with_alpha(x - 4, y - 4, w + 8, h + 8, c, || unsafe {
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
        })
    }
    /// Wrapped text, top aligned. Returns the height used.
    fn para(&self, s: &str, x: i32, y: i32, w: i32, h: i32, size: f32, c: Color) -> i32 {
        if self.pass != Pass::Text || w <= 0 || h <= 0 {
            return 0;
        }
        self.with_alpha(x - 4, y - 4, w + 8, h + 8, c, || unsafe {
            let font = self.font(size, 400, "Segoe UI");
            let old = SelectObject(self.dc, font.into());
            SetTextColor(self.dc, colorref(c));
            let mut text: Vec<u16> = s.encode_utf16().collect();
            let mut r = RECT { left: x, top: y, right: x + w, bottom: y + h };
            let used = DrawTextW(self.dc, &mut text, &mut r, DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL);
            SelectObject(self.dc, old);
            let _ = DeleteObject(font.into());
            used
        })
    }
    fn fill(&self, x: i32, y: i32, w: i32, h: i32, radius: i32, c: Color) {
        if self.pass != Pass::Shapes || w <= 0 || h <= 0 {
            return;
        }
        let (x, y, w, h, radius) = (self.q(x), self.q(y), self.q(w), self.q(h), self.q(radius));
        // `card`/`track` fills composite over the glass under them.
        self.with_alpha(x - 4, y - 4, w + 8, h + 8, c, || unsafe {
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
        })
    }
    fn ring(&self, x: i32, y: i32, w: i32, h: i32, radius: i32, c: Color) {
        if self.pass != Pass::Shapes {
            return;
        }
        let (x, y, w, h, radius) = (self.q(x), self.q(y), self.q(w), self.q(h), self.q(radius));
        // The `rim` and the `line` shadow rings composite over the
        // glass and whatever content they cross at the edge.
        self.with_alpha(x - 4, y - 4, w + 8, h + 8, c, || unsafe {
            let pen = CreatePen(PS_SOLID, self.ss, colorref(c));
            let op = SelectObject(self.dc, pen.into());
            let ob = SelectObject(self.dc, GetStockObject(NULL_BRUSH));
            let _ = RoundRect(self.dc, x, y, x + w, y + h, radius * 2, radius * 2);
            SelectObject(self.dc, ob);
            SelectObject(self.dc, op);
            let _ = DeleteObject(pen.into());
        })
    }
    fn circle(&self, cx: i32, cy: i32, r: i32, c: Color) {
        if self.pass != Pass::Shapes {
            return;
        }
        let (dcx, dcy, dr) = (self.q(cx), self.q(cy), self.q(r).max(1));
        // The `faint` resize grip and the pill's `dim` dot composite
        // over the glass (or the photo) under them.
        self.with_alpha(dcx - dr - 4, dcy - dr - 4, dr * 2 + 8, dr * 2 + 8, c, || self.circle_solid(cx, cy, r, c))
    }
    /// The disc itself, solid: `circle` composites it when the colour
    /// carries alpha, and `spark` draws many of them inside one
    /// compositing so their overlaps do not double up.
    fn circle_solid(&self, cx: i32, cy: i32, r: i32, c: Color) {
        let (cx, cy, r) = (self.q(cx), self.q(cy), self.q(r).max(1));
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
    /// A thick arc with round ends, for the action display's ring. Angles
    /// are degrees from the top, clockwise. Drawn as a row of overlapping
    /// discs: GDI's own Arc has square ends and no antialiasing, while the
    /// discs inherit the supersampling of the shapes pass.
    fn arc(&self, cx: f32, cy: f32, r: f32, width: f32, from: f32, sweep: f32, c: Color) {
        if self.pass != Pass::Shapes || sweep <= 0.0 || r <= 0.0 {
            return;
        }
        let steps = ((r * sweep.to_radians()) / 1.25).ceil().clamp(2.0, 720.0) as i32;
        // The whole arc composites once (its discs overlap), over the
        // glass under it: the action display's `track` ring.
        let e = (r + width / 2.0) * self.ss as f32;
        let (bx, by) = ((cx * self.ss as f32 - e).floor() as i32 - 4, (cy * self.ss as f32 - e).floor() as i32 - 4);
        let side = (2.0 * e).ceil() as i32 + 8;
        self.with_alpha(bx, by, side, side, c, || unsafe {
            // Discs placed in supersampled coordinates, not rounded to
            // whole logical pixels first, so the ring's edge does not
            // wobble.
            let brush = CreateSolidBrush(colorref(c));
            let pen = CreatePen(PS_SOLID, 1, colorref(c));
            let (ob, op) = (SelectObject(self.dc, brush.into()), SelectObject(self.dc, pen.into()));
            let rr = (width / 2.0 * self.ss as f32).max(1.0);
            for i in 0..=steps {
                let a = (from + sweep * i as f32 / steps as f32).to_radians();
                let (px, py) = ((cx + r * a.sin()) * self.ss as f32, (cy - r * a.cos()) * self.ss as f32);
                let _ = Ellipse(self.dc, (px - rr).round() as i32, (py - rr).round() as i32, (px + rr).round() as i32, (py + rr).round() as i32);
            }
            SelectObject(self.dc, ob);
            SelectObject(self.dc, op);
            let _ = DeleteObject(brush.into());
            let _ = DeleteObject(pen.into());
        })
    }
    /// One glyph of the system icon font, centred in a box.
    fn glyph(&self, g: char, x: i32, y: i32, w: i32, h: i32, size: f32, c: Color) {
        self.text_font(&g.to_string(), x, y, w, h, size, 400, c, 1, "Segoe Fluent Icons");
    }
    /// A labelled share bar: name, track, value. The `dim` label and
    /// the `track` fill carry alpha and composite through `text`/`fill`;
    /// the value and the filled share are opaque.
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
    /// A small history graph: values 0..=1, oldest first.
    fn spark(&self, values: &[f32], x: i32, y: i32, w: i32, h: i32, c: Color) {
        if self.pass != Pass::Shapes || values.len() < 2 || w <= 4 || h <= 4 { return; }
        // One compositing for the whole line: the memory sparkline is
        // `dim` over the `card` under it, and its overlapping discs must
        // not brighten where they cross.
        self.with_alpha(self.q(x) - 4, self.q(y) - 4, self.q(w) + 8, self.q(h) + 8, c, || {
            let step = w as f32 / (values.len() - 1) as f32;
            for (i, v) in values.iter().enumerate() {
                let px = x + (i as f32 * step) as i32;
                let py = y + h - (v.clamp(0.0, 1.0) * h as f32) as i32;
                self.circle_solid(px, py, 1, c);
                if i > 0 {
                    let prev = values[i - 1];
                    let qx = x + ((i - 1) as f32 * step) as i32;
                    let qy = y + h - (prev.clamp(0.0, 1.0) * h as f32) as i32;
                    for t in 1..4 {
                        self.circle_solid(qx + (px - qx) * t / 4, qy + (py - qy) * t / 4, 1, c);
                    }
                }
            }
        })
    }
    /// A picture, cropped to fill the box.
    fn picture(&self, p: &Pixels, x: i32, y: i32, w: i32, h: i32) {
        if self.pass != Pass::Shapes || p.w == 0 || p.h == 0 || w <= 0 || h <= 0 {
            return;
        }
        let (x, y, w, h) = (self.q(x), self.q(y), self.q(w), self.q(h));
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

/// The blurred wallpaper behind a widget, cropped to its place: the same
/// glass the bar uses in wallpaper mode, so the widget shows the desktop
/// through frosted glass instead of a flat tint. Cached per monitor and
/// blur strength, refreshed when the wallpaper changes.
fn glass_pixels(st: &State, x: i32, y: i32, w: i32, h: i32) -> Option<Pixels> {
    let blur = st.cfg.widgets.glass_blur;
    if blur <= 0.01 { return None; }
    let mon = smooth_platform::util::monitors().into_iter().find(|m| x + w / 2 >= m.x && x + w / 2 < m.x + m.w && y + h / 2 >= m.y && y + h / 2 < m.y + m.h)?;
    let rect = (mon.x, mon.y, mon.w, mon.h);
    let bucket = (blur * 10.0).round() as i32;
    let fresh = GLASS.with_borrow(|g| g.as_ref().is_some_and(|(r, b, at, _)| *r == rect && *b == bucket && at.elapsed() < std::time::Duration::from_secs(20)));
    if !fresh {
        let (sw, sh) = ((mon.w / 4).max(1) as u32, (mon.h / 4).max(1) as u32);
        let mut pic = smooth_platform::wallpaper::pixels(&smooth_platform::wallpaper::current(mon.x + mon.w / 2, mon.y + mon.h / 2), sw, sh);
        pic.blur((blur * 14.0).round().max(1.0) as usize);
        GLASS.with_borrow_mut(|g| *g = Some((rect, bucket, std::time::Instant::now(), pic)));
    }
    GLASS.with_borrow(|g| {
        let (_, _, _, pic) = g.as_ref()?;
        // Crop the widget's share of the quarter-size picture, scaled back
        // up with bilinear interpolation: nearest-neighbour (the old crop)
        // showed 4-pixel steps in the frosted glass.
        let (kx, ky) = (pic.w as f32 / mon.w as f32, pic.h as f32 / mon.h as f32);
        let (pw, ph) = (pic.w as i32, pic.h as i32);
        let at = |px: i32, py: i32, k: usize| pic.bgra[((py.clamp(0, ph - 1) * pw + px.clamp(0, pw - 1)) * 4) as usize + k] as f32;
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for row in 0..h {
            let fy = (y + row) as f32 * ky + (ky - 1.0) / 2.0 - mon.y as f32 * ky;
            let (y0, ty) = (fy.floor() as i32, fy - fy.floor());
            for col in 0..w {
                let fx = (x + col) as f32 * kx + (kx - 1.0) / 2.0 - mon.x as f32 * kx;
                let (x0, tx) = (fx.floor() as i32, fx - fx.floor());
                for k in 0..4 {
                    let v = (at(x0, y0, k) * (1.0 - tx) + at(x0 + 1, y0, k) * tx) * (1.0 - ty)
                        + (at(x0, y0 + 1, k) * (1.0 - tx) + at(x0 + 1, y0 + 1, k) * tx) * ty;
                    out.push(v.round().clamp(0.0, 255.0) as u8);
                }
            }
        }
        Some(Pixels { w: w as u32, h: h as u32, bgra: out })
    })
}

/// Paint one layered window and put it on screen at (x, y), w×h.
///
/// The background and the shapes are drawn into a bitmap `SS` times bigger,
/// box-filtered down (premultiplication happens once, at the end, on the
/// reduced picture, so the filter itself works on plain colours), then the
/// text is drawn at the real size over it. Colours with alpha composite
/// over the pixels under them in both passes (`Canvas::with_alpha`), so
/// the filter and the text both work on the glass as it really looks at
/// that spot, tinted wallpaper included. Rounded corners get a
/// signed-distance coverage instead of the old in/out test, so the edge
/// fades over one pixel instead of stair-stepping. `alpha` is the window's
/// whole opacity (widget setting × any fade). With `luma`, there is no
/// background at all: the caller paints on black and the brightness of what
/// it painted becomes the alpha (the Minimal action display).
///
/// Cost, once a second per widget: a 4× bitmap, its fill, and one pass over
/// it to reduce. A big 900×900 widget is 3.2M supersampled pixels, a few
/// milliseconds; a usual 300×200 one is 240k, well under a millisecond of
/// filtering. `SS` = 2 rather than 3 keeps that at 4× instead of 9× the
/// pixels for an edge that is already smooth.
fn render_layered(
    handle: isize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    scale: f32,
    radius: f32,
    alpha: f32,
    luma: bool,
    fill_bg: &dyn Fn(&mut [u8]),
    paint: &dyn Fn(&Canvas, &mut Vec<(i32, i32, i32, i32, Btn)>),
) -> Vec<(i32, i32, i32, i32, Btn)> {
    let mut buttons = vec![];
    if w <= 0 || h <= 0 {
        return buttons;
    }
    unsafe {
        let screen = GetDC(None);
        let make = |bw: i32, bh: i32| -> Option<(HDC, HBITMAP, HGDIOBJ, *mut u8)> {
            let dc = CreateCompatibleDC(Some(screen));
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: bw, biHeight: -bh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
                ..Default::default()
            };
            match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bmp) => {
                    let old = SelectObject(dc, bmp.into());
                    SetBkMode(dc, TRANSPARENT);
                    Some((dc, bmp, old, bits as *mut u8))
                }
                Err(_) => {
                    let _ = DeleteDC(dc);
                    None
                }
            }
        };
        let (big, small) = (make(w * SS, h * SS), make(w, h));
        let (Some(big), Some(small)) = (big, small) else {
            for made in [big, small].into_iter().flatten() {
                SelectObject(made.0, made.2);
                let _ = DeleteObject(made.1.into());
                let _ = DeleteDC(made.0);
            }
            ReleaseDC(None, screen);
            return buttons;
        };
        // Background, then the shapes pass at SS times the size.
        fill_bg(std::slice::from_raw_parts_mut(big.3, (w * SS * h * SS * 4) as usize));
        let cv = Canvas { dc: big.0, w, h, scale, ss: SS, pass: Pass::Shapes, bits: big.3, bw: w * SS, bh: h * SS };
        paint(&cv, &mut vec![]);
        // Reduce: a plain 2×2 box filter (SS is 2), colours only.
        {
            let src = std::slice::from_raw_parts(big.3, (w * SS * h * SS * 4) as usize);
            let dst = std::slice::from_raw_parts_mut(small.3, (w * h * 4) as usize);
            let bw = (w * SS) as usize;
            for row in 0..h as usize {
                for col in 0..w as usize {
                    let at = ((row * SS as usize) * bw + col * SS as usize) * 4;
                    let out = (row * w as usize + col) * 4;
                    for k in 0..3 {
                        let sum = src[at + k] as u32 + src[at + 4 + k] as u32 + src[at + bw * 4 + k] as u32 + src[at + bw * 4 + 4 + k] as u32;
                        dst[out + k] = ((sum + 2) / 4) as u8;
                    }
                    dst[out + 3] = 255;
                }
            }
        }
        // The text pass, at the real size, over the reduced picture.
        let cv = Canvas { dc: small.0, w, h, scale, ss: 1, pass: Pass::Text, bits: small.3, bw: w, bh: h };
        paint(&cv, &mut buttons);
        // Corners and transparency, premultiplied for the compositor.
        {
            let px = std::slice::from_raw_parts_mut(small.3, (w * h * 4) as usize);
            let r = radius.clamp(0.0, (w.min(h) as f32) / 2.0);
            let (hx, hy) = (w as f32 / 2.0, h as f32 / 2.0);
            for row in 0..h {
                for col in 0..w {
                    let i = ((row * w + col) * 4) as usize;
                    let a = if luma {
                        // Painted on black: brightness is the coverage, and
                        // the colour is already premultiplied by it.
                        px[i].max(px[i + 1]).max(px[i + 2]) as f32 * alpha
                    } else {
                        let (qx, qy) = ((col as f32 + 0.5 - hx).abs() - (hx - r), (row as f32 + 0.5 - hy).abs() - (hy - r));
                        let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
                        255.0 * alpha * (0.5 - d).clamp(0.0, 1.0)
                    };
                    let a = a.clamp(0.0, 255.0);
                    // On black the colour is premultiplied already; only
                    // the fade still applies to it.
                    let f = if luma { alpha } else { a / 255.0 };
                    for k in 0..3 {
                        px[i + k] = (px[i + k] as f32 * f).round() as u8;
                    }
                    px[i + 3] = a.round() as u8;
                }
            }
        }
        let (mut at, mut size, mut from) = (POINT { x, y }, SIZE { cx: w, cy: h }, POINT { x: 0, y: 0 });
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let _ = UpdateLayeredWindow(hwnd(handle), Some(screen), Some(&mut at), Some(&mut size), Some(small.0), Some(&mut from), COLORREF(0), Some(&blend), ULW_ALPHA);
        for (dc, bmp, old, _) in [big, small] {
            SelectObject(dc, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(dc);
        }
        ReleaseDC(None, screen);
    }
    buttons
}

fn draw(st: &State, kind: WidgetKind, handle: isize, w: i32, h: i32) {
    let cfg = st.cfg.widgets.get(kind);
    // Per-widget tint recolours the accent; the palette itself is copied.
    let mut pal_owned = st.pal;
    if let Some((r, g, b)) = parse_tint(&cfg.tint) {
        pal_owned.accent = Color { r, g, b, a: 1.0 };
    }
    let pal = &pal_owned;
    let (wx, wy) = WINS.with_borrow(|wins| wins.get(&handle).map(|s| (s.x, s.y)).unwrap_or((0, 0)));
    // The glass itself: blurred wallpaper under a tint, like the bar, at the
    // supersampled size so the reduction has something to smooth.
    let glass = if kind == WidgetKind::Photo { None } else { glass_pixels(st, wx, wy, w * SS, h * SS) };
    let note_tint = if kind == WidgetKind::Notes {
        st.cfg.widgets.notes_list.get(st.cfg.widgets.note_index).and_then(|n| parse_tint(&n.color))
    } else { None };
    let bg = match note_tint {
        Some((r, g, b)) => Color { r, g, b, a: 1.0 },
        None => pal.solid,
    };
    let (br, bgc, bb) = ((bg.r * 255.0) as u8, (bg.g * 255.0) as u8, (bg.b * 255.0) as u8);
    let opacity = cfg.opacity.unwrap_or(st.cfg.widgets.opacity).clamp(0.35, 1.0);
    let fill_bg = |px: &mut [u8]| match &glass {
        Some(g) if g.bgra.len() == px.len() => {
            // Tint share grows with opacity; the rest is frosted desktop.
            let t = 0.35 + 0.5 * opacity;
            for (p, src) in px.as_chunks_mut::<4>().0.iter_mut().zip(g.bgra.as_chunks::<4>().0) {
                *p = [
                    (src[0] as f32 * (1.0 - t) + bb as f32 * t) as u8,
                    (src[1] as f32 * (1.0 - t) + bgc as f32 * t) as u8,
                    (src[2] as f32 * (1.0 - t) + br as f32 * t) as u8,
                    255,
                ];
            }
        }
        _ => {
            for p in px.as_chunks_mut::<4>().0 {
                *p = [bb, bgc, br, 255];
            }
        }
    };
    let scale = ((unsafe { GetDpiForWindow(hwnd(handle)) } as f32 / 96.0).clamp(0.75, 3.0) * cfg.text_scale).clamp(0.6, 4.0);
    let locked = st.cfg.widgets.locked;
    let paint = |cv: &Canvas, buttons: &mut Vec<(i32, i32, i32, i32, Btn)>| {
        // Soft shadow along the bottom and right edges, inside the window.
        for i in 0..5 {
            cv.ring(i, i + 2, w - i * 2, h - i * 2 - 2, RADIUS, pal.line);
        }
        content(st, kind, cv, buttons, pal);
        cv.ring(0, 0, w, h, RADIUS, pal.rim);
        if !locked {
            // The resize grip, bottom right.
            for i in 0..3 {
                let o = 6 + i * 5;
                cv.circle(w - o, h - 6, 1, pal.faint);
                cv.circle(w - 6, h - o, 1, pal.faint);
            }
        }
    };
    let buttons = render_layered(handle, wx, wy, w, h, scale, RADIUS as f32, opacity, false, &fill_bg, &paint);
    WINS.with_borrow_mut(|wins| {
        if let Some(s) = wins.get_mut(&handle) {
            s.buttons = buttons;
        }
    });
}

fn content(st: &State, kind: WidgetKind, cv: &Canvas, buttons: &mut Vec<(i32, i32, i32, i32, Btn)>, pal: &smooth_core::color::Palette) {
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
            let wcfg = &st.cfg.widgets;
            let shifted = st.now + wcfg.clock_tz_offset.unwrap_or(0) as i64 * 60;
            let secs = shifted.rem_euclid(86_400);
            let format = if wcfg.clock_format == 0 { if st.h24() { 1 } else { 2 } } else { wcfg.clock_format };
            let big = clock_label(secs, format, wcfg.clock_seconds);
            cv.text(&big, pad, pad, inner, (h as f32 * 0.52) as i32, if wcfg.clock_seconds { 36.0 } else { 44.0 }, 600, pal.text, 0);
            let date = capital(&long_date(Date::of(shifted)));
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
                // The coming days, as far as they fit.
                let mut fy = top + (102.0 * s) as i32;
                for day in wth.days.iter().skip(1).take(4) {
                    if fy + (18.0 * s) as i32 > h - pad { break; }
                    let name: String = weekday_short(day.0.weekday()).chars().take(3).collect();
                    let low = if st.cfg.weather.units == Units::Fahrenheit { day.1 * 1.8 + 32.0 } else { day.1 };
                    let high = if st.cfg.weather.units == Units::Fahrenheit { day.2 * 1.8 + 32.0 } else { day.2 };
                    cv.text_font(sky_glyph(day.3, true), pad, fy, (22.0 * s) as i32, (18.0 * s) as i32, 12.0, 400, pal.text, 0, "Segoe UI Emoji");
                    cv.text(&forecast_line(&capital(&name), low.round() as i32, high.round() as i32), pad + (26.0 * s) as i32, fy, inner - (26.0 * s) as i32, (18.0 * s) as i32, 12.0, 400, pal.dim, 0);
                    fy += (20.0 * s) as i32;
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
            let count = st.cfg.widgets.notes_list.len().max(1);
            let index = st.cfg.widgets.note_index.min(count - 1);
            let label = format!("{} / {}", index + 1, count);
            cv.text(&label, w - pad - (150.0 * s) as i32, pad - (4.0 * s) as i32, (54.0 * s) as i32, (18.0 * s) as i32, 11.0, 600, pal.faint, 2);
            for (i, (glyph, btn)) in [("‹", Btn::NoteNav(-1)), ("›", Btn::NoteNav(1)), ("+", Btn::AddNote), ("●", Btn::NoteColor)].into_iter().enumerate() {
                let bx = w - pad - ((3 - i) as f32 * 24.0 * s) as i32 - (20.0 * s) as i32;
                let bw = (20.0 * s) as i32;
                cv.fill(bx, pad - (4.0 * s) as i32, bw, (18.0 * s) as i32, (6.0 * s) as i32, pal.card);
                cv.text(glyph, bx, pad - (6.0 * s) as i32, bw, (20.0 * s) as i32, 12.0, 600, pal.text, 1);
                buttons.push((bx, pad - (4.0 * s) as i32, bw, (18.0 * s) as i32, btn));
            }
            let _ = NOTE_COLORS;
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
            // CPU and memory history, oldest to newest.
            let hist: Vec<(f32, f32)> = HISTORY.with_borrow(|hist| hist.iter().copied().collect());
            let gy = y + row + (2.0 * s) as i32;
            if gy + (24.0 * s) as i32 <= h - pad && hist.len() >= 2 {
                cv.fill(pad, gy, inner, (24.0 * s) as i32, (7.0 * s) as i32, pal.card);
                cv.spark(&hist.iter().map(|v| v.0).collect::<Vec<_>>(), pad + 6, gy + 3, inner - 12, (24.0 * s) as i32 - 6, pal.accent);
                cv.spark(&hist.iter().map(|v| v.1).collect::<Vec<_>>(), pad + 6, gy + 3, inner - 12, (24.0 * s) as i32 - 6, pal.dim);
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
                    let fmt = |v: f64| format!("{}:{:02}", (v / 60.0) as i32, (v % 60.0) as i32);
                    cv.text(&format!("{} / {}", fmt(track.now()), fmt(track.duration)), pad, y + (6.0 * s) as i32, inner, (16.0 * s) as i32, 11.0, 400, pal.faint, 2);
                    if track.can_seek {
                        buttons.push((pad, y - (6.0 * s) as i32, inner, (16.0 * s) as i32, Btn::SeekBar(pad, inner, track.duration)));
                    }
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
                for (glyph, delta, bx) in [("−", -0.1f32, pad), ("+", 0.1f32, w - pad - (32.0 * s) as i32)] {
                    let bw2 = (32.0 * s) as i32;
                    cv.fill(bx, by, bw2, (36.0 * s) as i32, (10.0 * s) as i32, pal.card);
                    cv.text(glyph, bx, by, bw2, (36.0 * s) as i32, 16.0, 600, pal.text, 1);
                    buttons.push((bx, by, bw2, (36.0 * s) as i32, Btn::Volume(delta)));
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
                    let icon = ICONS.with_borrow_mut(|cache| cache.entry(path.clone()).or_insert_with(|| smooth_platform::apps::icon(path, 32)).clone());
                    let mut tx = pad + (12.0 * s) as i32;
                    if let Some(icon) = &icon {
                        let size = (20.0 * s) as i32;
                        cv.picture(icon, tx, y + ((row - (6.0 * s) as i32 - size) / 2), size, size);
                        tx += size + (8.0 * s) as i32;
                    }
                    cv.text(&name, tx, y, w - pad - tx - (8.0 * s) as i32, row - (6.0 * s) as i32, 13.0, 500, pal.text, 0);
                    buttons.push((pad, y, inner, row - (6.0 * s) as i32, Btn::Open(path.clone())));
                    y += row;
                }
            }
        }
        WidgetKind::Photo => {
            let path = if st.cfg.widgets.photo_slideshow && !st.cfg.widgets.photo_folder.is_empty() {
                let folder = st.cfg.widgets.photo_folder.clone();
                let files = FOLDER.with_borrow_mut(|cache| {
                    if cache.as_ref().is_none_or(|(f, _)| *f != folder) {
                        let mut list: Vec<String> = std::fs::read_dir(&folder)
                            .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| ["jpg", "jpeg", "png", "webp", "bmp"].iter().any(|x| e.eq_ignore_ascii_case(x)))).map(|p| p.to_string_lossy().into_owned()).collect())
                            .unwrap_or_default();
                        list.sort();
                        *cache = Some((folder.clone(), list));
                    }
                    cache.as_ref().map(|(_, l)| l.clone()).unwrap_or_default()
                });
                if files.is_empty() {
                    st.cfg.widgets.photo_path.clone()
                } else {
                    let step = (st.now / st.cfg.widgets.photo_interval.max(5) as i64).rem_euclid(files.len() as i64);
                    files[step as usize].clone()
                }
            } else {
                st.cfg.widgets.photo_path.clone()
            };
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

// ---------------------------------------------------------------------------
// Smooth Windows build: the little pill at the top of the screen.
//
// An original take on a common idea (a small glass pill at the top edge
// saying what is playing / timing / copied / shelved, click to expand):
// no code, asset or design from other docks. It floats above normal
// windows, never takes the keyboard, and leaves while something is full
// screen on the main display. Discord calls are not detected on their
// own: a call only shows here if Windows reports it as media.

const TOP_CLASS: PCWSTR = w!("SmoothTopPill");
thread_local! {
    static TOP_EXPANDED: RefCell<bool> = const { RefCell::new(false) };
    static TOP_BUTTONS: RefCell<Vec<(i32, i32, i32, i32, Btn)>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn top_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let (x, y) = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
        match m {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let act = TOP_BUTTONS.with_borrow(|b| {
                    b.iter().find(|(bx, by, bw, bh, _)| x >= *bx && x < bx + bw && y >= *by && y < by + bh).map(|(_, _, _, _, b)| b.clone())
                });
                match act {
                    Some(Btn::Media(cmd)) => push(DeskEv::Media(cmd)),
                    Some(Btn::TimerPause) => push(DeskEv::TimerPause),
                    Some(Btn::Volume(d)) => push(DeskEv::Volume(d)),
                    _ => {
                        TOP_EXPANDED.with_borrow_mut(|v| *v = !*v);
                        push(DeskEv::Refresh);
                    }
                }
                LRESULT(0)
            }
            WM_RBUTTONDOWN => {
                TOP_EXPANDED.with_borrow_mut(|v| *v = false);
                push(DeskEv::Refresh);
                LRESULT(0)
            }
            WM_SYSCOMMAND | WM_CLOSE => LRESULT(0),
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

/// What the top pill would say, and whether there is anything to say.
fn top_face(st: &State) -> (smooth_core::config::TopPillFace, String, String) {
    use smooth_core::config::TopPillFace as F;
    let copy = if st.cfg.feeds.clipboard {
        st.stash.items.iter().find(|i| matches!(i.kind, smooth_core::stash::StashKind::Text(_))).map(|i| i.line()).filter(|t| !t.is_empty())
    } else {
        None
    };
    let shelf = st.stash.items.iter().find(|i| matches!(i.kind, smooth_core::stash::StashKind::Files(_))).and_then(|i| match &i.kind {
        smooth_core::stash::StashKind::Files(f) => Some(f.len()),
        _ => None,
    });
    let face = smooth_core::config::top_pill_face(st.timer.is_some(), st.track.is_some(), copy.is_some(), shelf.is_some());
    match face {
        F::Timer => {
            let t = st.timer.as_ref().unwrap();
            (face, smooth_core::date::countdown(t.left().as_secs_f32().ceil() as i64), tr(if t.focus { "Focus" } else { "Timer" }).into())
        }
        F::Music => {
            let t = st.track.as_ref().unwrap();
            (face, t.title.clone(), t.artist.clone())
        }
        F::Copy => (face, copy.unwrap_or_default(), tr("Last copy").into()),
        F::Shelf => (face, format!("{} {}", shelf.unwrap_or(0), tr("files on the shelf")), tr("Shelf").into()),
        F::Clock => (face, st.clock(minutes(st.now)), capital(&long_date(Date::of(st.now)))),
    }
}

impl Desk {
    fn top_window(&mut self) -> Option<isize> {
        if let Some(h) = self.top {
            return Some(h);
        }
        unsafe {
            if !self.top_registered {
                let hi = GetModuleHandleW(None).ok()?;
                let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(top_proc), hInstance: hi.into(), lpszClassName: TOP_CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
                self.top_registered = RegisterClassW(&wc) != 0;
            }
            if !self.top_registered {
                return None;
            }
            let hi = GetModuleHandleW(None).ok()?;
            let handle = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, TOP_CLASS, w!(""), WS_POPUP, 0, 0, 200, 40, None, None, Some(hi.into()), None).ok()?;
            let on = BOOL(1);
            let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(handle, windows::Win32::Graphics::Dwm::DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
            self.top = Some(id(handle));
            self.top
        }
    }

    fn sync_top(&mut self, st: &State, covered: &[isize], visible: bool) {
        let mon = smooth_platform::util::monitors().into_iter().find(|m| m.primary);
        let Some(mon) = mon else { return };
        let expanded = TOP_EXPANDED.with_borrow(|v| *v);
        // The pill no longer appears when the mouse touches the top of the
        // screen: that mode is migrated to Off in the config, and nothing
        // here watches the pointer any more. Always, or never.
        let covered_here = st.cfg.bar.hide_fullscreen && covered.contains(&mon.id);
        let show = smooth_core::config::top_pill_shown(st.cfg.top_pill.mode, visible, covered_here, false, expanded);
        if !show {
            if let Some(handle) = self.top {
                unsafe { let _ = ShowWindow(hwnd(handle), SW_HIDE); }
            }
            return;
        }
        let Some(handle) = self.top_window() else { return };
        let scale = mon.scale.clamp(0.75, 3.0);
        let (face, title, sub) = top_face(st);
        let (w, h) = if expanded {
            ((380.0 * scale) as i32, (124.0 * scale) as i32)
        } else {
            let base = match face {
                smooth_core::config::TopPillFace::Clock => 170.0,
                smooth_core::config::TopPillFace::Timer => 210.0,
                smooth_core::config::TopPillFace::Shelf => 250.0,
                _ => 300.0,
            };
            ((base * scale) as i32, (40.0 * scale) as i32)
        };
        let (x, y) = (mon.x + (mon.w - w) / 2, mon.y + (8.0 * scale) as i32);
        unsafe {
            let _ = SetWindowPos(hwnd(handle), Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        draw_top(st, handle, x, y, w, h, scale, face, &title, &sub, expanded);
    }
}

fn draw_top(st: &State, handle: isize, x: i32, y: i32, w: i32, h: i32, scale: f32, face: smooth_core::config::TopPillFace, title: &str, sub: &str, expanded: bool) {
    use smooth_core::config::TopPillFace as F;
    let pal = &st.pal;
    let glass = glass_pixels(st, x, y, w * SS, h * SS);
    let bg = pal.solid;
    let (br, bgc, bb) = ((bg.r * 255.0) as u8, (bg.g * 255.0) as u8, (bg.b * 255.0) as u8);
    let fill_bg = |px: &mut [u8]| match &glass {
        Some(g) if g.bgra.len() == px.len() => {
            for (p, src) in px.as_chunks_mut::<4>().0.iter_mut().zip(g.bgra.as_chunks::<4>().0) {
                *p = [(src[0] as f32 * 0.35 + bb as f32 * 0.65) as u8, (src[1] as f32 * 0.35 + bgc as f32 * 0.65) as u8, (src[2] as f32 * 0.35 + br as f32 * 0.65) as u8, 255];
            }
        }
        _ => {
            for p in px.as_chunks_mut::<4>().0 {
                *p = [bb, bgc, br, 255];
            }
        }
    };
    let paint = |cv: &Canvas, buttons: &mut Vec<(i32, i32, i32, i32, Btn)>| {
        let pad = (16.0 * scale) as i32;
        let dot = match face {
            F::Timer => pal.warn,
            F::Music => pal.accent,
            F::Copy => pal.good,
            F::Shelf => pal.dim,
            F::Clock => pal.accent,
        };
        cv.circle(pad + (5.0 * scale) as i32, if expanded { pad + (12.0 * scale) as i32 } else { h / 2 }, (5.0 * scale) as i32, dot);
        let tx = pad + (20.0 * scale) as i32;
        if expanded {
            cv.text(title, tx, pad - (4.0 * scale) as i32, w - tx - pad, (26.0 * scale) as i32, 15.0, 600, pal.text, 0);
            cv.text(sub, tx, pad + (24.0 * scale) as i32, w - tx - pad, (22.0 * scale) as i32, 12.5, 400, pal.dim, 0);
            let by = h - pad - (38.0 * scale) as i32;
            let bw = (52.0 * scale) as i32;
            let mut bx = (w - bw * 3) / 2;
            let glyphs: Vec<(&str, Btn)> = match face {
                F::Music => {
                    let playing = st.track.as_ref().is_some_and(|t| t.playing);
                    vec![("⏮", Btn::Media(media::Cmd::Prev)), (if playing { "⏸" } else { "▶" }, Btn::Media(media::Cmd::Toggle)), ("⏭", Btn::Media(media::Cmd::Next))]
                }
                F::Timer => vec![(if st.timer.as_ref().is_some_and(|t| t.paused.is_some()) { "▶" } else { "⏸" }, Btn::TimerPause)],
                _ => vec![],
            };
            if face == F::Timer {
                bx = (w - bw) / 2;
            }
            for (g, b) in glyphs {
                cv.fill(bx, by, bw - (8.0 * scale) as i32, (38.0 * scale) as i32, (12.0 * scale) as i32, pal.card);
                cv.text(g, bx, by, bw - (8.0 * scale) as i32, (38.0 * scale) as i32, 16.0, 600, pal.text, 1);
                buttons.push((bx, by, bw - (8.0 * scale) as i32, (38.0 * scale) as i32, b));
                bx += bw;
            }
        } else if sub.is_empty() || face == F::Clock {
            cv.text(title, tx, 0, w - tx - pad, h, 14.0, 600, pal.text, 0);
        } else {
            cv.text(title, tx, (2.0 * scale) as i32, w - tx - pad, h / 2, 13.0, 600, pal.text, 0);
            cv.text(sub, tx, h / 2 - (2.0 * scale) as i32, w - tx - pad, h / 2, 11.5, 400, pal.dim, 0);
        }
        cv.ring(0, 0, w, h, h / 2, pal.rim);
    };
    // Pill corners: radius is half the height when collapsed.
    let radius = if expanded { 22.0 * scale } else { h as f32 / 2.0 };
    let buttons = render_layered(handle, x, y, w, h, scale, radius, 242.0 / 255.0, false, &fill_bg, &paint);
    TOP_BUTTONS.with_borrow_mut(|b| *b = buttons);
}

// ---------------------------------------------------------------------------
// Smooth Windows build: the action display (OSD).
//
// A small glass window that says what just changed — volume, brightness,
// music, microphone — then fades away. It is topmost but click-through
// (WS_EX_TRANSPARENT) and never takes the keyboard, so it cannot steal a
// click or a key from whatever is under it. The state lives in
// `State::osd`; this only draws it, moves its fill towards the target and
// clears it when its time is up. The app wakes the desk tick every 16 ms
// while it animates or fades, and not at all once it is gone.

const OSD_CLASS: PCWSTR = w!("SmoothOsd");

unsafe extern "system" fn osd_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_SYSCOMMAND | WM_CLOSE => LRESULT(0),
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

/// How big each style is before the user's size and the screen's scale.
fn osd_base(style: smooth_core::config::OsdStyle, text: &str) -> (f32, f32) {
    use smooth_core::config::OsdStyle as S;
    let chars = text.chars().count() as f32;
    match style {
        S::Circle => (180.0, 180.0),
        S::Arc => (210.0, 140.0),
        S::Bar => (300.0, 96.0),
        S::GlassPill => ((190.0 + chars * 7.5).clamp(250.0, 430.0), 64.0),
        S::Minimal => ((120.0 + chars * 11.0).clamp(200.0, 430.0), 84.0),
    }
}

impl Desk {
    fn osd_window(&mut self) -> Option<isize> {
        if let Some(h) = self.osd {
            return Some(h);
        }
        unsafe {
            if !self.osd_registered {
                let hi = GetModuleHandleW(None).ok()?;
                let wc = WNDCLASSW { lpfnWndProc: Some(osd_proc), hInstance: hi.into(), lpszClassName: OSD_CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
                self.osd_registered = RegisterClassW(&wc) != 0;
            }
            if !self.osd_registered {
                return None;
            }
            let hi = GetModuleHandleW(None).ok()?;
            let handle = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT,
                OSD_CLASS,
                w!(""),
                WS_POPUP,
                0,
                0,
                200,
                100,
                None,
                None,
                Some(hi.into()),
                None,
            )
            .ok()?;
            let on = BOOL(1);
            let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(handle, windows::Win32::Graphics::Dwm::DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
            self.osd = Some(id(handle));
            self.osd
        }
    }

    fn osd_hide(&mut self) {
        if self.osd_shown {
            if let Some(handle) = self.osd {
                unsafe { let _ = ShowWindow(hwnd(handle), SW_HIDE); }
            }
            self.osd_shown = false;
        }
    }

    /// Draw the action display from the state, or take it away. Called
    /// wherever the widgets are synced, plus on the desk tick while it
    /// animates. In a game nothing of ours is in the way, as before; over a
    /// full-screen video it still shows, like the volume pill did.
    pub fn sync_osd(&mut self, st: &mut State, _covered: &[isize], visible: bool, game: bool) {
        let now = std::time::Instant::now();
        if st.osd.as_ref().is_some_and(|o| o.until <= now) {
            st.osd = None;
        }
        if st.osd.is_none() || !visible || game {
            self.osd_hide();
            return;
        }
        let Some(mon) = smooth_platform::util::monitors().into_iter().find(|m| m.primary) else {
            self.osd_hide();
            return;
        };
        // The fill eases towards its target: an exponential approach with a
        // 55 ms time constant is ~95% there in 165 ms, whatever the frame
        // rate, and a held volume key keeps retargeting it smoothly.
        let (style, text, fade) = {
            let o = st.osd.as_mut().unwrap();
            let dt = now.saturating_duration_since(o.at).as_secs_f32() * 1000.0;
            o.at = now;
            let target = smooth_core::config::osd_frac(o.frac);
            o.shown += (target - o.shown) * (1.0 - (-dt / 55.0).exp());
            if (target - o.shown).abs() < 0.0015 {
                o.shown = target;
            }
            let fade_in = (now.saturating_duration_since(o.born).as_secs_f32() / 0.12).clamp(0.0, 1.0);
            let fade_out = (o.until.saturating_duration_since(now).as_secs_f32() / 0.18).clamp(0.0, 1.0);
            let f = fade_in.min(fade_out);
            (o.style, o.text.clone(), f * f * (3.0 - 2.0 * f))
        };
        let mscale = mon.scale.clamp(0.75, 3.0);
        let scale = mscale * st.cfg.osd.size();
        let (bw, bh) = osd_base(style, &text);
        let (w, h) = ((bw * scale).round() as i32, (bh * scale).round() as i32);
        // Room for the bar on its edge, so BottomCenter sits above it.
        let bar_room = (st.cfg.bar.height + 16.0) * mscale;
        let margin = 20.0 * mscale;
        use smooth_core::config::{Edge, OsdPlace as P};
        let bottom = mon.y as f32 + mon.h as f32 - margin - h as f32 - if st.cfg.bar.edge == Edge::Bottom { bar_room } else { 0.0 };
        let top = mon.y as f32 + margin + if st.cfg.bar.edge == Edge::Top { bar_room } else { 0.0 };
        let (x, y) = match st.cfg.osd.place {
            P::BottomCenter => (mon.x + (mon.w - w) / 2, bottom.round() as i32),
            P::TopCenter => (mon.x + (mon.w - w) / 2, top.round() as i32),
            P::Center => (mon.x + (mon.w - w) / 2, mon.y + (mon.h - h) / 2),
            P::BottomRight => ((mon.x as f32 + mon.w as f32 - margin - w as f32).round() as i32, bottom.round() as i32),
            P::TopRight => ((mon.x as f32 + mon.w as f32 - margin - w as f32).round() as i32, top.round() as i32),
        };
        let Some(handle) = self.osd_window() else { return };
        unsafe {
            let _ = SetWindowPos(hwnd(handle), Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        self.osd_shown = true;
        draw_osd(st, handle, x, y, w, h, scale, fade);
    }
}

fn draw_osd(st: &State, handle: isize, x: i32, y: i32, w: i32, h: i32, scale: f32, fade: f32) {
    use smooth_core::config::OsdStyle as S;
    let Some(o) = &st.osd else { return };
    let pal = &st.pal;
    let accent = Color::parse(&st.cfg.osd.accent).unwrap_or(pal.accent);
    let s = scale;
    let shown = smooth_core::config::osd_frac(o.shown);
    let sweep = smooth_core::config::osd_sweep(o.style, shown);
    let (glyph, text, sub, style) = (o.glyph, o.text.clone(), o.sub.clone(), o.style);
    let minimal = style == S::Minimal;
    let glass = if minimal { None } else { glass_pixels(st, x, y, w * SS, h * SS) };
    let bg = pal.solid;
    let (br, bgc, bb) = ((bg.r * 255.0) as u8, (bg.g * 255.0) as u8, (bg.b * 255.0) as u8);
    let fill_bg = |px: &mut [u8]| {
        if minimal {
            px.fill(0);
            return;
        }
        match &glass {
            Some(g) if g.bgra.len() == px.len() => {
                for (p, src) in px.as_chunks_mut::<4>().0.iter_mut().zip(g.bgra.as_chunks::<4>().0) {
                    *p = [(src[0] as f32 * 0.35 + bb as f32 * 0.65) as u8, (src[1] as f32 * 0.35 + bgc as f32 * 0.65) as u8, (src[2] as f32 * 0.35 + br as f32 * 0.65) as u8, 255];
                }
            }
            _ => {
                for p in px.as_chunks_mut::<4>().0 {
                    *p = [bb, bgc, br, 255];
                }
            }
        }
    };
    // `track`, `dim` and `rim` keep their alpha: `Canvas` composites
    // them over the glass pixels under them, as in the widgets and the
    // top pill. (They used to be flattened over `pal.solid` here, which
    // was close on this mostly-solid glass but not the real background.)
    let track = pal.track;
    let dim = pal.dim;
    let paint = |cv: &Canvas, _buttons: &mut Vec<(i32, i32, i32, i32, Btn)>| {
        let chars = text.chars().count();
        let big = if chars <= 5 { 25.0 } else if chars <= 12 { 18.0 } else { 14.0 };
        match style {
            S::Circle => {
                let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
                let r = (w.min(h) as f32) / 2.0 - 14.0 * s;
                cv.arc(cx, cy, r, 10.0 * s, 0.0, 360.0, track);
                cv.arc(cx, cy, r, 10.0 * s, 0.0, sweep, accent);
                cv.glyph(glyph, 0, (cy - 42.0 * s) as i32, w, (34.0 * s) as i32, 24.0, accent);
                cv.text(&text, (10.0 * s) as i32, (cy - 6.0 * s) as i32, w - (20.0 * s) as i32, (34.0 * s) as i32, big, 600, pal.text, 1);
                if !sub.is_empty() {
                    cv.text(&sub, (10.0 * s) as i32, (cy + 28.0 * s) as i32, w - (20.0 * s) as i32, (20.0 * s) as i32, 11.5, 400, dim, 1);
                }
            }
            S::Arc => {
                let (cx, cy) = (w as f32 / 2.0, h as f32 - 38.0 * s);
                let r = (w as f32 / 2.0 - 20.0 * s).min(h as f32 - 48.0 * s);
                cv.arc(cx, cy, r, 10.0 * s, -90.0, 180.0, track);
                cv.arc(cx, cy, r, 10.0 * s, -90.0, sweep, accent);
                cv.glyph(glyph, 0, (cy - 60.0 * s) as i32, w, (30.0 * s) as i32, 21.0, accent);
                cv.text(&text, (10.0 * s) as i32, (cy - 30.0 * s) as i32, w - (20.0 * s) as i32, (32.0 * s) as i32, big - 2.0, 600, pal.text, 1);
                if !sub.is_empty() {
                    cv.text(&sub, (10.0 * s) as i32, h - (26.0 * s) as i32, w - (20.0 * s) as i32, (18.0 * s) as i32, 11.0, 400, dim, 1);
                }
            }
            S::Bar => {
                let pad = (20.0 * s) as i32;
                cv.glyph(glyph, pad, (14.0 * s) as i32, (38.0 * s) as i32, (38.0 * s) as i32, 23.0, accent);
                if !sub.is_empty() {
                    cv.text(&sub, pad + (48.0 * s) as i32, (18.0 * s) as i32, w - pad * 2 - (150.0 * s) as i32, (28.0 * s) as i32, 13.0, 400, dim, 0);
                }
                cv.text(&text, w - pad - (120.0 * s) as i32, (12.0 * s) as i32, (120.0 * s) as i32, (36.0 * s) as i32, big - 3.0, 600, pal.text, 2);
                let (ty, th) = (h - (34.0 * s) as i32, (9.0 * s).max(5.0) as i32);
                cv.fill(pad, ty, w - pad * 2, th, th / 2, track);
                let fw = ((w - pad * 2) as f32 * shown) as i32;
                if fw > 0 {
                    cv.fill(pad, ty, fw.max(th), th, th / 2, accent);
                }
            }
            S::GlassPill => {
                let pad = (18.0 * s) as i32;
                cv.glyph(glyph, pad, 0, (36.0 * s) as i32, h, 21.0, accent);
                let (bw, bx) = ((92.0 * s) as i32, w - pad - (92.0 * s) as i32);
                let (by, bh) = (h / 2 - (3.0 * s) as i32, (6.0 * s).max(4.0) as i32);
                cv.fill(bx, by, bw, bh, bh / 2, track);
                let fw = (bw as f32 * shown) as i32;
                if fw > 0 {
                    cv.fill(bx, by, fw.max(bh), bh, bh / 2, accent);
                }
                let tx = pad + (46.0 * s) as i32;
                if sub.is_empty() {
                    cv.text(&text, tx, 0, bx - tx - (12.0 * s) as i32, h, 16.0, 600, pal.text, 0);
                } else {
                    cv.text(&text, tx, (5.0 * s) as i32, bx - tx - (12.0 * s) as i32, h / 2, 15.0, 600, pal.text, 0);
                    cv.text(&sub, tx, h / 2 - (3.0 * s) as i32, bx - tx - (12.0 * s) as i32, h / 2, 11.5, 400, dim, 0);
                }
            }
            S::Minimal => {
                // No glass at all: white on a soft shadow, readable on any
                // wallpaper, in either theme.
                let size = if chars <= 8 { 25.0 } else if chars <= 16 { 19.0 } else { 15.0 };
                let total = 46.0 * s + chars as f32 * size * 0.58 * s;
                let start = ((w as f32 - total) / 2.0).max(6.0 * s) as i32;
                let lift = if sub.is_empty() { 0 } else { (8.0 * s) as i32 };
                let shadow = Color { r: 0.10, g: 0.10, b: 0.12, a: 1.0 };
                for (dx, dy, glyph_c, text_c) in [(2.0 * s, 2.0 * s, shadow, shadow), (0.0, 0.0, accent, Color::WHITE)] {
                    cv.glyph(glyph, start + dx as i32, dy as i32 - lift, (40.0 * s) as i32, h, 25.0, glyph_c);
                    cv.text(&text, start + (46.0 * s) as i32 + dx as i32, dy as i32 - lift, w - start - (52.0 * s) as i32, h, size, 600, text_c, 0);
                }
                if !sub.is_empty() {
                    let grey = Color { r: 0.85, g: 0.85, b: 0.88, a: 1.0 };
                    cv.text(&sub, (8.0 * s) as i32, h - (30.0 * s) as i32, w - (16.0 * s) as i32, (20.0 * s) as i32, 12.0, 400, grey, 1);
                }
            }
        }
        if !minimal {
            let radius = if style == S::GlassPill { h / 2 } else { (22.0 * s) as i32 };
            cv.ring(0, 0, w, h, radius, pal.rim);
        }
    };
    let radius = match style {
        S::GlassPill => h as f32 / 2.0,
        S::Circle => (w.min(h) as f32) / 2.0 - 2.0 * s,
        _ => 22.0 * s,
    };
    render_layered(handle, x, y, w, h, scale, radius, 0.97 * fade, minimal, &fill_bg, &paint);
}
