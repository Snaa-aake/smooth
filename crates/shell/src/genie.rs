//! Windows go into their icon on the bar, and come out of it again.
//!
//! Windows asks the shell where a window goes when it is minimised (`HSHELL_GETMINRECT`), and waits for the answer. That is
//! the moment to lay the cloth over the window and to switch off what Windows would show. If anything is missing, the
//! answer alone is given, and Windows' own animation goes to the icon.
use smooth_compose::genie::{Cloth, Stage};
use smooth_core::Rect;
use smooth_platform::{util, wins};
use std::collections::HashMap;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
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
/// Whoever asks does not wait longer. Windows itself gives up after a tenth of a second.
const PATIENCE: Duration = Duration::from_millis(90);

enum Job {
    Away(isize, Rect, SyncSender<()>),
    Back(isize, Rect),
}

/// `time` is zero when it is not wanted.
pub fn set_up(time: Duration, bar: isize) {
    BAR.store(bar, SeqCst);
    let ms = time.as_millis() as u32;
    if TIME.swap(ms, SeqCst) == 0 && ms > 0 && WINDOW.load(SeqCst) == 0 {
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
    let way = std::env::var("GENIE_WAY").unwrap_or_default();
    if way == "a" {
        let t = Instant::now();
        let ok = wins::iconic(h) && theirs(h, false);
        eprintln!("G only off {ok} {:?}", t.elapsed());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(900));
            theirs(h, true);
        });
        return 1;
    }
    if way == "c" && wins::iconic(h) {
        if let Some(p) = PLACES.lock().unwrap().get(&h) {
            let (x, y) = (nest.cx().clamp(p.x, p.right()), nest.cy().clamp(p.y, p.bottom()));
            unsafe { (*q).to = [x, y, x + 1.0, y + 1.0].map(|v| v as i16) };
        }
    }
    if (way == "e" || way == "f") && wins::iconic(h) {
        let (x, y) = if way == "e" { (nest.x, -32000.0) } else { (-32000.0, -32000.0) };
        unsafe { (*q).to = [x, y, x + 1.0, y + 1.0].map(|v| v as i16) };
    }
    if way == "d" {
        theirs(h, false);
    }
    // Coming back is up to `back`; here it is Windows that shows it.
    if wins::iconic(h) {
        let (tx, rx) = sync_channel(1);
        if send(Job::Away(h, nest, tx)) {
            let _ = rx.recv_timeout(PATIENCE);
        }
    }
    1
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
    began: Instant,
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
        let mut show = Show { win, stage, corner: (0.0, 0.0), flight: None };
        let at = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|m| GetSystemMetrics(m));
        let how = if std::env::var_os("GENIE_STAY").is_some() { SWP_SHOWWINDOW } else { Default::default() };
        let _ = SetWindowPos(win, Some(HWND_TOPMOST), at[0], at[1], at[2], at[3], SWP_NOACTIVATE | how);
        let mut m = MSG::default();
        loop {
            if show.flight.is_none() {
                if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                    return Ok(());
                }
                DispatchMessageW(&m);
            }
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
            for j in std::mem::take(&mut *JOBS.lock().unwrap()) {
                show.begin(j);
            }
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
}
impl Show {
    fn begin(&mut self, j: Job) {
        match j {
            Job::Away(h, nest, tx) => {
                // Many at once, as with "show desktop", are too much of it.
                let busy = self.flight.as_ref().is_some_and(|f| f.window != h && f.began.elapsed() < Duration::from_millis(50));
                // First of all: the cloth may take longer than Windows waits.
                if !busy && theirs(h, false) {
                    self.finish();
                    theirs(h, false);
                    self.flight = self.lay(h, nest, false);
                    if self.flight.is_none() {
                        theirs(h, true);
                    }
                }
                let _ = tx.send(());
            }
            Job::Back(h, nest) => {
                // Halfway into the icon it turns around.
                if let Some(f) = self.flight.as_mut().filter(|f| f.window == h) {
                    f.back = true;
                    return;
                }
                self.finish();
                self.flight = self.lay(h, nest, true);
                if self.flight.is_none() {
                    wins::activate(h);
                }
            }
        }
    }
    /// The cloth on top of the window, or in the icon.
    fn lay(&mut self, h: isize, nest: Rect, back: bool) -> Option<Flight> {
        unsafe {
            let t2 = Instant::now();
            let at = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|m| GetSystemMetrics(m));
            self.corner = (at[0] as f32, at[1] as f32);
            let below = HWND(BAR.load(SeqCst) as _);
            let after = if IsWindow(Some(below)).as_bool() { below } else { HWND_TOPMOST };
            let _ = SetWindowPos(self.win, Some(after), at[0], at[1], at[2], at[3], SWP_NOACTIVATE | SWP_SHOWWINDOW);
            eprintln!("G shown in {:?}", t2.elapsed());
        }
        let t = if back { 1.0 } else { 0.0 };
        let t1 = Instant::now();
        let made = self.stage.take(h).and_then(|cloth| {
            eprintln!("G taken in {:?}", t1.elapsed());
            let known = PLACES.lock().unwrap().get(&h).copied();
            let place = known.filter(|p| (p.w - cloth.size.0).abs() < 3.0 && (p.h - cloth.size.1).abs() < 3.0).or_else(|| wins::home(h, cloth.size));
            let Some(place) = place else {
                self.stage.drop(cloth);
                return None;
            };
            let now = Instant::now();
            let (x, y) = self.corner;
            let f = Flight { window: h, cloth, place: place.offset(-x, -y), nest: nest.offset(-x, -y), t, back, began: now, last: now };
            let _ = self.stage.pose(&f.cloth, f.place, f.nest, t);
            Some(f)
        });
        eprintln!("G take and pose {:?} made {}", t1.elapsed(), made.is_some());
        if made.is_none() {
            self.hide();
        }
        made
    }
    fn step(&mut self) {
        let Some(f) = &mut self.flight else { return };
        let now = Instant::now();
        // A pause of the computer is no reason to jump.
        let by = (now - f.last).as_secs_f32().min(0.05) * 1000.0 / TIME.load(SeqCst).max(1) as f32;
        f.last = now;
        f.t = (f.t + if f.back { -by } else { by }).clamp(0.0, 1.0);
        let _ = self.stage.pose(&f.cloth, f.place, f.nest, f.t);
        eprintln!("G t {:.2} posed in {:?}", f.t, now.elapsed());
        let there = f.t == if f.back { 0.0 } else { 1.0 };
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
            theirs(f.window, false);
            wins::activate(f.window);
            eprintln!("G asked back");
            // The real one is there before its picture goes.
            let began = Instant::now();
            while wins::iconic(f.window) && began.elapsed() < Duration::from_millis(400) {
                std::thread::sleep(Duration::from_millis(4));
            }
            for _ in 0..3 {
                let _ = unsafe { DwmFlush() };
            }
        }
        self.stage.drop(f.cloth);
        self.hide();
        theirs(f.window, true);
    }
    /// Nothing may lie over everything while there is nothing to see: games would notice.
    fn hide(&self) {
        if std::env::var_os("GENIE_STAY").is_some() {
            return;
        }
        unsafe {
            let _ = ShowWindow(self.win, SW_HIDE);
        }
    }
}
