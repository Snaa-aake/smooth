//! What Windows lets another program do while a window is minimised. Prints, shows, and leaves.
#![allow(clippy::all)]
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! { static LOG: RefCell<Vec<(Instant, String)>> = const { RefCell::new(vec![]) }; static KEPT: RefCell<Option<(smooth_compose::genie::Stage, smooth_compose::genie::Cloth)>> = const { RefCell::new(None) }; static OFF: RefCell<bool> = const { RefCell::new(false) }; static HOOK: RefCell<u32> = const { RefCell::new(0) }; }
fn log(s: String) { LOG.with_borrow_mut(|l| l.push((Instant::now(), s))) }

unsafe extern "system" fn child(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_PAINT {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut p);
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            let mid = r.bottom / 2;
            FillRect(dc, &RECT { bottom: mid, ..r }, CreateSolidBrush(COLORREF(0x0000ff)));
            FillRect(dc, &RECT { top: mid, ..r }, CreateSolidBrush(COLORREF(0xff0000)));
            let _ = EndPaint(h, &p);
            return LRESULT(0);
        }
        if m == WM_DESTROY { PostQuitMessage(0); }
        DefWindowProcW(h, m, w, l)
    }
}
unsafe extern "system" fn host(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m != 0 && m == HOOK.with_borrow(|x| *x) {
            if w.0 & 0x7fff == 5 {
                let p = l.0 as *mut u8;
                let raw: Vec<u8> = (0..24).map(|i| *p.add(i)).collect();
                let src = HWND(isize::from_le_bytes(raw[..8].try_into().unwrap()) as _);
                let (mut b, mut g) = (RECT::default(), RECT::default());
                let _ = DwmGetWindowAttribute(src, DWMWA_EXTENDED_FRAME_BOUNDS, &mut b as *mut _ as _, 16);
                let _ = GetWindowRect(src, &mut g);
                let v = BOOL(1);
                let off = if !IsIconic(src).as_bool() || OFF.with_borrow(|o| !*o) { None } else { Some(DwmSetWindowAttribute(src, DWMWA_TRANSITIONS_FORCEDISABLED, &v as *const _ as _, 4)) };
                log(format!("GETMINRECT iconic {} bounds {b:?} rect {g:?} off {off:?}", IsIconic(src).as_bool()));
                let rc = p.add(8) as *mut i16;
                let mut wp = WINDOWPLACEMENT { length: 44, ..Default::default() };
                let _ = GetWindowPlacement(src, &mut wp);
                log(format!("placement flags {:?} show {} normal {:?}", wp.flags, wp.showCmd, wp.rcNormalPosition));
                if IsIconic(src).as_bool() && OFF.with_borrow(|o| *o) {
                    let t = Instant::now();
                    let st = smooth_compose::genie::Stage::new(h.0 as isize).unwrap();
                    if let Some(c) = st.take(src.0 as isize) {
                        let _ = st.pose(&c, smooth_shapes::rect(107.0, 100.0, 386.0, 293.0), smooth_shapes::rect(700.0, 690.0, 24.0, 24.0), 0.0);
                        log(format!("covered in {:.1}", t.elapsed().as_secs_f64() * 1e3));
                        KEPT.with_borrow_mut(|k| *k = Some((st, c)));
                    }
                }
                for (i, v) in [900i16, 700, 940, 740].into_iter().enumerate() { *rc.add(i) = v; }
                return LRESULT(1);
            }
            log(format!("shell {}", w.0));
        }
        DefWindowProcW(h, m, w, l)
    }
}
unsafe extern "system" fn event(_: HWINEVENTHOOK, e: u32, _: HWND, o: i32, _: i32, _: u32, _: u32) { if o == 0 { log(format!("event {e:#x}")) } }
fn pump(ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    let mut m = MSG::default();
    while Instant::now() < end {
        unsafe { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } }
        std::thread::sleep(Duration::from_millis(1));
    }
}
fn pixel(x: i32, y: i32) -> String {
    unsafe { let dc = GetDC(None); let c = GetPixel(dc, x, y).0; ReleaseDC(None, dc); format!("{:02x}{:02x}{:02x}", c & 255, c >> 8 & 255, c >> 16 & 255) }
}
fn flush(t0: Instant) { LOG.with_borrow_mut(|l| for (t, s) in l.drain(..) { println!("  {:>7.1} ms {s}", t.saturating_duration_since(t0).as_secs_f64() * 1e3) }) }
fn window(class: PCWSTR, f: WNDPROC, ex: WINDOW_EX_STYLE, st: WINDOW_STYLE, r: (i32, i32, i32, i32)) -> HWND {
    unsafe {
        let hi = GetModuleHandleW(None).unwrap();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: f, hInstance: hi.into(), lpszClassName: class, ..Default::default() });
        CreateWindowExW(ex, class, class, st | WS_VISIBLE, r.0, r.1, r.2, r.3, None, None, Some(hi.into()), None).unwrap()
    }
}
fn thumb(host: HWND, src: HWND, from: RECT, to: RECT, id: Option<isize>) -> Result<isize> {
    unsafe {
        let id = match id { Some(i) => i, None => DwmRegisterThumbnail(host, src)? };
        DwmUpdateThumbnailProperties(id, &DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY, rcDestination: to, rcSource: from, opacity: 255, fVisible: true.into(), ..Default::default() })?;
        Ok(id)
    }
}
fn main() {
    unsafe {
        if std::env::args().nth(1).as_deref() == Some("child") {
            window(w!("GenieChild"), Some(child), WINDOW_EX_STYLE(0), WS_OVERLAPPEDWINDOW, (100, 100, 400, 300));
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
            return;
        }
        println!("screen {}x{}", GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let mut a = ANIMATIONINFO { cbSize: 8, iMinAnimate: 1 };
        println!("animation on: {:?}", SystemParametersInfoW(SPI_SETANIMATION, 8, Some(&mut a as *mut _ as _), Default::default()));
        let mut p = std::process::Command::new(std::env::current_exe().unwrap()).arg("child").spawn().unwrap();
        pump(1500);
        let c = FindWindowW(w!("GenieChild"), None).unwrap();
        // Like the window of the bar: nothing of its own, lets clicks through, over everything.
        let o = window(w!("GenieHost"), Some(host), WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_LAYERED, WS_POPUP, (0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)));
        let _ = SetLayeredWindowAttributes(o, COLORREF(0), 255, LWA_ALPHA);
        println!("shell hook: {:?}", RegisterShellHookWindow(o));
        HOOK.with_borrow_mut(|h| *h = RegisterWindowMessageW(w!("SHELLHOOK")));
        SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, None, Some(event), 0, 0, WINEVENT_OUTOFCONTEXT);
        println!("child there: top {} bottom {}", pixel(300, 180), pixel(300, 350));
        let set = |on: bool| { let v = BOOL(on as i32); let _ = DwmSetWindowAttribute(c, DWMWA_TRANSITIONS_FORCEDISABLED, &v as *const _ as _, 4); };
        for off in [false, true, true] {
            println!("== switched off in the message: {off}");
            set(false);
            OFF.with_borrow_mut(|o| *o = off);
            pump(300);
            let t0 = Instant::now();
            let _ = ShowWindowAsync(c, SW_MINIMIZE);
            for _ in 0..8 { pump(5); log(format!("home {} way {}", pixel(300, 180), pixel(600, 420))); }
            if let Some((st, c)) = KEPT.take() { log("cloth away".into()); st.drop(c); }
            for _ in 0..4 { pump(5); log(format!("home {} way {}", pixel(300, 180), pixel(600, 420))); }
            flush(t0);
            pump(600);
            println!("  back:");
            let t0 = Instant::now();
            let _ = ShowWindowAsync(c, SW_RESTORE);
            for _ in 0..8 { pump(5); log(format!("iconic {} home {} way {}", IsIconic(c).as_bool(), pixel(300, 180), pixel(600, 420))); }
            pump(600);
            flush(t0);
            set(false);
        }
        let _ = p.kill();
    }
}
