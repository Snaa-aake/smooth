//! Windows go into their icon on the bar, and come out of it again.
//!
//! What Windows would show has to be off before a window is minimised; once it asks where to (`HSHELL_GETMINRECT`) that is too
//! late. So the cloth is prepared when the pointer is on the button that minimises, and laid over the window when it is pressed.
//! A click on an icon of the bar does all of it at once. For any other way, the place of the icon is the answer, and
//! Windows' own animation goes there.
use smooth_compose::genie::{Cloth, Stage};
use smooth_core::Rect;
use smooth_platform::{util, wins};
use std::collections::HashMap;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::SeqCst};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The icons of the windows, and where the windows were when they were last looked at. In pixels of the desktop.
static NESTS: LazyLock<Mutex<HashMap<isize, Rect>>> = LazyLock::new(Default::default);
static PLACES: LazyLock<Mutex<HashMap<isize, Rect>>> = LazyLock::new(Default::default);
static JOBS: LazyLock<Mutex<Vec<Job>>> = LazyLock::new(Default::default);
/// How long it takes, in milliseconds. 0: not at all.
static TIME: AtomicU32 = AtomicU32::new(0);
/// The window everything is drawn in, and the bar, which stays above it.
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static BAR: AtomicIsize = AtomicIsize::new(0);
/// How long the cloth lies there for a window that does not go.
const PATIENCE: Duration = Duration::from_millis(400);
/// How long a window that came back stays under its picture.
const DRAWING: Duration = Duration::from_millis(280);

enum Job {
    Away(isize, Rect),
    Back(isize, Rect),
}

/// `time` is zero when it is not wanted.
pub fn set_up(time: Duration, bar: isize) {
    BAR.store(bar, SeqCst);
    let ms = time.as_millis() as u32;
    if TIME.swap(ms, SeqCst) == 0 && ms > 0 {
        let w = WINDOW.load(SeqCst);
        if w != 0 {
            // It sleeps while it is not wanted.
            let _ = unsafe { PostMessageW(Some(HWND(w as _)), WM_APP, WPARAM(0), LPARAM(0)) };
            return;
        }
        util::thread("genie", || {
            if let Err(e) = run() {
                eprintln!("no genie: {e}");
            }
        });
    }
}
pub fn on() -> bool {
    TIME.load(SeqCst) > 0
}
pub fn nests(all: HashMap<isize, Rect>) {
    let _ = std::fs::write(std::env::temp_dir().join("nests.txt"), all.iter().map(|(h, r)| format!("{h} {} {}\n", r.cx() as i32, r.cy() as i32)).collect::<String>());
    *NESTS.lock().unwrap() = all;
}
/// Remember where these windows are: a minimised one no longer knows.
pub fn look(list: impl Iterator<Item = isize>) {
    let mut p = PLACES.lock().unwrap();
    for h in list {
        if let Some(r) = wins::seen(h) {
            p.insert(h, r);
        }
    }
    if p.len() > 300 {
        p.retain(|h, _| wins::exists(*h));
    }
}

/// The answer to `HSHELL_GETMINRECT`. `l` points to a window and to the place of its icon, four short numbers.
pub fn asked(l: isize) -> isize {
    #[repr(C)]
    struct Question {
        window: isize,
        to: [i16; 4],
    }
    if l == 0 || !on() {
        return 0;
    }
    let q = l as *mut Question;
    let h = unsafe { (*q).window };
    let Some(nest) = NESTS.lock().unwrap().get(&h).copied() else { return 0 };
    unsafe { (*q).to = [nest.x, nest.y, nest.right(), nest.bottom()].map(|v| v as i16) };
    1
}
/// Minimise a window into its icon. `false`: somebody else has to.
pub fn away(h: isize) -> bool {
    let nest = NESTS.lock().unwrap().get(&h).copied();
    on() && !wins::iconic(h) && nest.is_some_and(|n| send(Job::Away(h, n)))
}
/// Bring a minimised window back out of its icon. `false`: somebody else has to.
pub fn back(h: isize) -> bool {
    let nest = NESTS.lock().unwrap().get(&h).copied();
    on() && wins::iconic(h) && nest.is_some_and(|n| send(Job::Back(h, n)))
}
fn send(j: Job) -> bool {
    let w = WINDOW.load(SeqCst);
    if w == 0 {
        return false;
    }
    JOBS.lock().unwrap().push(j);
    unsafe { PostMessageW(Some(HWND(w as _)), WM_APP, WPARAM(0), LPARAM(0)).is_ok() }
}

struct Flight {
    window: isize,
    cloth: Cloth,
    place: Rect,
    nest: Rect,
    /// 0 in its place, 1 in the icon.
    t: f32,
    back: bool,
    /// It lies still until the window is gone, but not longer than this.
    still: Option<Instant>,
    last: Instant,
}

/// Windows' own animation of a window. `false` when it does not listen to us, as with programs run as administrator.
fn theirs(h: isize, on: bool) -> bool {
    let off = BOOL::from(!on);
    unsafe { DwmSetWindowAttribute(HWND(h as _), DWMWA_TRANSITIONS_FORCEDISABLED, &off as *const _ as _, size_of::<BOOL>() as u32).is_ok() }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}

/// The window whose button for minimising is under the pointer.
fn aimed(p: POINT) -> Option<isize> {
    unsafe {
        let at = WindowFromPoint(p);
        let root = GetAncestor(at, GA_ROOT);
        let h = root.0 as isize;
        if !NESTS.lock().unwrap().contains_key(&h) {
            return None;
        }
        let r = wins::seen(h)?;
        let (x, y) = (p.x as f32 - r.x, p.y as f32 - r.y);
        // Asking makes the other program work, so only where such a button can be.
        if p.y as f32 > r.y + 80.0 || (p.x as f32) < r.right() - 420.0 {
            return None;
        }
        let place = LPARAM(((p.y as u16 as u32) << 16 | p.x as u16 as u32) as i32 as isize);
        let says = |w: HWND| {
            let mut v = 0usize;
            let asked = SendMessageTimeoutW(w, WM_NCHITTEST, WPARAM(0), place, SMTO_ABORTIFHUNG, 30, Some(&mut v)).0 != 0;
            asked.then_some(v as u32)
        };
        let button = match says(root) {
            Some(HTMINBUTTON) => true,
            // The usual title bar does not tell its buttons apart to others. There are three, and this is the first.
            Some(HTCAPTION) => {
                let mut b = RECT::default();
                let known = DwmGetWindowAttribute(root, DWMWA_CAPTION_BUTTON_BOUNDS, &mut b as *mut _ as _, size_of::<RECT>() as u32).is_ok();
                let (left, wide) = (b.left as f32, (b.right - b.left) as f32);
                known && wide > 0.0 && x >= left - 8.0 && x < left + wide * 0.36 && y >= 0.0 && y <= b.bottom as f32
            }
            _ => at != root && says(at) == Some(HTMINBUTTON),
        };
        button.then_some(h)
    }
}
fn pressed() -> bool {
    unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 || GetAsyncKeyState(VK_RBUTTON.0 as i32) < 0 }
}

fn run() -> Result<()> {
    unsafe {
        let class = w!("SmoothGenie");
        let hi = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: class, ..Default::default() });
        let style = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_LAYERED;
        let win = CreateWindowExW(style, class, w!(""), WS_POPUP, 0, 0, 1, 1, None, None, Some(hi.into()), None)?;
        let _ = SetLayeredWindowAttributes(win, COLORREF(0), 255, LWA_ALPHA);
        let stage = Stage::new(win.0 as isize)?;
        WINDOW.store(win.0 as isize, SeqCst);
        let mut show = Show { win, stage, corner: (0.0, 0.0), flight: None, ready: None, pointer: POINT::default() };
        let mut m = MSG::default();
        loop {
            if show.flight.is_none() {
                // On the button it matters to be quick. Nobody gets there and presses it within the longer time.
                let time = if show.ready.is_some() {
                    8
                } else if on() {
                    60
                } else {
                    u32::MAX
                };
                MsgWaitForMultipleObjects(None, false, time, QS_ALLINPUT);
            }
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
            for j in std::mem::take(&mut *JOBS.lock().unwrap()) {
                show.begin(j);
            }
            show.watch();
            show.step();
        }
    }
}

struct Show {
    win: HWND,
    stage: Stage,
    /// Of the whole desktop.
    corner: (f32, f32),
    flight: Option<Flight>,
    /// For the window whose button is under the pointer. Not shown yet.
    ready: Option<Flight>,
    pointer: POINT,
}
impl Show {
    fn begin(&mut self, j: Job) {
        eprintln!(
            "G job {}",
            match &j {
                Job::Away(h, _) => format!("away {h}"),
                Job::Back(h, _) => format!("back {h}"),
            }
        );
        match j {
            Job::Away(h, nest) => {
                self.finish();
                self.unready();
                if theirs(h, false) {
                    if let Some(mut f) = self.cut(h, nest, false) {
                        f.still = Some(Instant::now() + PATIENCE);
                        self.show(f);
                        // It has to be seen before what is below goes.
                        for _ in 0..2 {
                            let _ = unsafe { DwmFlush() };
                        }
                    } else {
                        theirs(h, true);
                    }
                }
                wins::minimize(h);
            }
            Job::Back(h, nest) => {
                // Halfway into the icon it turns around.
                if let Some(f) = self.flight.as_mut().filter(|f| f.window == h) {
                    f.back = true;
                    return;
                }
                self.finish();
                self.unready();
                match self.cut(h, nest, true) {
                    Some(f) => self.show(f),
                    None => wins::activate(h),
                }
            }
        }
    }
    /// Is the pointer about to minimise something?
    fn watch(&mut self) {
        if self.flight.is_some() || !on() {
            return self.unready();
        }
        let mut p = POINT::default();
        let moved = unsafe { GetCursorPos(&mut p) }.is_ok() && p != self.pointer;
        if let Some(h) = self.ready.as_ref().map(|f| f.window) {
            let gone = wins::iconic(h);
            if gone || pressed() {
                let Some(mut f) = self.ready.take() else { return };
                if let Some(r) = wins::seen(h) {
                    f.place = r.offset(-self.corner.0, -self.corner.1);
                }
                f.still = (!gone).then(|| Instant::now() + PATIENCE);
                return self.show(f);
            }
        }
        if !moved {
            return;
        }
        self.pointer = p;
        let h = if pressed() { None } else { aimed(p) };
        if h == self.ready.as_ref().map(|f| f.window) {
            return;
        }
        self.unready();
        if let Some(h) = h {
            let nest = NESTS.lock().unwrap().get(&h).copied();
            self.ready = nest.filter(|_| theirs(h, false)).and_then(|n| self.cut(h, n, false));
            if self.ready.is_none() {
                theirs(h, true);
            }
        }
    }
    fn unready(&mut self) {
        if let Some(f) = self.ready.take() {
            self.stage.drop(f.cloth);
            theirs(f.window, true);
        }
    }
    /// The cloth for a window, not shown yet.
    fn cut(&mut self, h: isize, nest: Rect, back: bool) -> Option<Flight> {
        self.corner = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN) as f32, GetSystemMetrics(SM_YVIRTUALSCREEN) as f32) };
        let cloth = self.stage.take(h, back)?;
        let place = wins::seen(h).or_else(|| {
            let known = PLACES.lock().unwrap().get(&h).copied();
            known.filter(|p| (p.w - cloth.size.0).abs() < 3.0 && (p.h - cloth.size.1).abs() < 3.0).or_else(|| wins::home(h, cloth.size))
        });
        let Some(place) = place else {
            self.stage.drop(cloth);
            return None;
        };
        let (x, y) = self.corner;
        Some(Flight { window: h, cloth, place: place.offset(-x, -y), nest: nest.offset(-x, -y), t: if back { 1.0 } else { 0.0 }, back, still: None, last: Instant::now() })
    }
    /// On top of the window, or in the icon.
    fn show(&mut self, mut f: Flight) {
        let _ = self.stage.pose(&f.cloth, f.place, f.nest, f.t);
        unsafe {
            let below = HWND(BAR.load(SeqCst) as _);
            let after = if IsWindow(Some(below)).as_bool() { below } else { HWND_TOPMOST };
            let (w, h) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
            let _ = SetWindowPos(self.win, Some(after), self.corner.0 as i32, self.corner.1 as i32, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        f.last = Instant::now();
        self.flight = Some(f);
    }
    fn step(&mut self) {
        let Some(f) = &mut self.flight else { return };
        let now = Instant::now();
        let gone = wins::iconic(f.window);
        if let Some(until) = f.still {
            if gone {
                f.still = None;
            } else if pressed() && wins::exists(f.window) {
                // As long as the button is held, nothing is decided.
                f.still = Some(until.max(now + PATIENCE));
            } else if now > until || !wins::exists(f.window) {
                return self.finish();
            }
            f.last = now;
        } else {
            // A pause of the computer is no reason to jump.
            let by = (now - f.last).as_secs_f32().min(0.05) * 1000.0 / TIME.load(SeqCst).max(1) as f32;
            f.last = now;
            f.t = (f.t + if f.back { -by } else { by }).clamp(0.0, 1.0);
            let _ = self.stage.pose(&f.cloth, f.place, f.nest, f.t);
        }
        let there = f.still.is_none() && (f.t == if f.back { 0.0 } else { 1.0 } || !gone);
        // Waits for the next picture of the screen.
        if unsafe { DwmFlush() }.is_err() {
            std::thread::sleep(Duration::from_millis(8));
        }
        if there {
            self.finish();
        }
    }
    /// Straight to the end, wherever it is.
    fn finish(&mut self) {
        let Some(f) = self.flight.take() else { return };
        if f.back {
            let _ = self.stage.pose(&f.cloth, f.place, f.nest, 0.0);
            let _ = self.stage.hold(&f.cloth, f.place);
            let _ = unsafe { DwmFlush() };
            theirs(f.window, false);
            eprintln!("G brings {}", f.window);
            wins::activate(f.window);
            eprintln!("G brought, iconic {}", wins::iconic(f.window));
            // The real one is there before its picture goes.
            let began = Instant::now();
            while wins::iconic(f.window) && began.elapsed() < Duration::from_millis(400) {
                std::thread::sleep(Duration::from_millis(4));
            }
            // Programs draw themselves anew, and some show white until then.
            let (mut place, began) = (None, Instant::now());
            while began.elapsed() < DRAWING && JOBS.lock().unwrap().is_empty() {
                let _ = unsafe { DwmFlush() };
                // At first it is still finding its place. Later it is somebody who moves it.
                if began.elapsed() > Duration::from_millis(120) {
                    let now = wins::seen(f.window);
                    if *place.get_or_insert(now) != now {
                        break;
                    }
                }
            }
        }
        self.stage.drop(f.cloth);
        self.hide();
        theirs(f.window, true);
    }
    /// Nothing may lie over everything while there is nothing to see: games would notice.
    fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.win, SW_HIDE);
        }
    }
}
