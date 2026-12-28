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

thread_local! { static LOG: RefCell<Vec<(Instant, String)>> = const { RefCell::new(vec![]) }; static OFF: RefCell<bool> = const { RefCell::new(false) }; static HOOK: RefCell<u32> = const { RefCell::new(0) }; }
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
                let off = if IsIconic(src).as_bool() || OFF.with_borrow(|o| !*o) { None } else { Some(DwmSetWindowAttribute(src, DWMWA_TRANSITIONS_FORCEDISABLED, &v as *const _ as _, 4)) };
                log(format!("GETMINRECT iconic {} bounds {b:?} rect {g:?} off {off:?}", IsIconic(src).as_bool()));
                let rc = p.add(8) as *mut i16;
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
            flush(t0);
            pump(600);
            set(false);
            let _ = ShowWindowAsync(c, SW_RESTORE);
            pump(900);
            flush(Instant::now());
        }
        println!("== the cloth");
        let stage = smooth_compose::genie::Stage::new(o.0 as isize).unwrap();
        let mut b = RECT::default();
        let _ = DwmGetWindowAttribute(c, DWMWA_EXTENDED_FRAME_BOUNDS, &mut b as *mut _ as _, 16);
        let win = smooth_shapes::rect(b.left as f32, b.top as f32, (b.right - b.left) as f32, (b.bottom - b.top) as f32);
        let icon = smooth_shapes::rect(700.0, 690.0, 24.0, 24.0);
        set(true);
        let _ = ShowWindow(c, SW_MINIMIZE);
        // A plain ground, to see where the picture ends.
        let ground = window(w!("GenieGround"), Some(host), WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, WS_POPUP, (0, 0, 1024, 768));
        let dc = GetDC(Some(ground)); FillRect(dc, &RECT { left: 0, top: 0, right: 1024, bottom: 768 }, CreateSolidBrush(COLORREF(0x00ff00))); ReleaseDC(Some(ground), dc);
        let _ = SetWindowPos(o, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        pump(300);
        let t = Instant::now();
        let cloth = stage.take(c.0 as isize);
        println!("  taken {} in {:.1} ms", cloth.is_some(), t.elapsed().as_secs_f64() * 1e3);
        if let Some(cloth) = &cloth {
            for t in [0.0f32, 0.2, 0.4, 0.6, 0.8, 0.95] {
                stage.pose(cloth, win, icon, t).unwrap();
                pump(150);
                let sc = GetDC(None); let mem = CreateCompatibleDC(Some(sc)); let bm = CreateCompatibleBitmap(sc, 1024, 768); let old = SelectObject(mem, bm.into());
                let _ = BitBlt(mem, 0, 0, 1024, 768, Some(sc), 0, 0, SRCCOPY);
                let mut bi = BITMAPINFO::default(); bi.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: 1024, biHeight: -768, biPlanes: 1, biBitCount: 32, ..Default::default() };
                let mut px = vec![0u32; 1024 * 768];
                GetDIBits(mem, bm, 0, 768, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
                SelectObject(mem, old); let _ = DeleteObject(bm.into()); let _ = DeleteDC(mem); ReleaseDC(None, sc);
                let lines: Vec<_> = (0..=400).map(|k| smooth_motion::genie::line(win, icon, t, k as f32 / 400.0)).collect();
                let (mut worst, mut holes, mut rows, mut missing) = (0i32, 0, 0, 0);
                for y in 0..768i32 {
                    let at = lines.iter().min_by(|a, b| (a.2 - y as f32 - 0.5).abs().total_cmp(&(b.2 - y as f32 - 0.5).abs())).unwrap();
                    let inside = lines[0].2 + 2.0 < y as f32 && (y as f32) < lines[400].2 - 2.0;
                    let row = &px[(y * 1024) as usize..((y + 1) * 1024) as usize];
                    let green = |p: &u32| *p & 0xffffff == 0x00ff00;
                    let (l, r) = (row.iter().position(|p| !green(p)), row.iter().rposition(|p| !green(p)));
                    if !inside { continue; }
                    rows += 1;
                    let (Some(l), Some(r)) = (l, r) else { missing += 1; continue };
                    holes += row[l..=r].iter().filter(|p| green(p)).count();
                    worst = worst.max((l as i32 - at.0.round() as i32).abs()).max((r as i32 + 1 - at.1.round() as i32).abs());
                }
                println!("  t {t}: rows {rows} missing {missing} holes {holes} worst edge {worst} px");
                for y in (90..740).step_by(26) { println!("    {}", (0..64).map(|x| match px[y * 1024 + x * 16] & 0xffffff { 0x00ff00 => '.', p if p >> 16 > 128 && p & 255 < 128 => 'R', p if p & 255 > 128 && p >> 16 < 128 => 'B', _ => '#' }).collect::<String>()); }
            }
            let t = Instant::now();
            for i in 0..120 { stage.pose(cloth, win, icon, i as f32 / 120.0).unwrap(); }
            println!("  a frame: {:.2} ms", t.elapsed().as_secs_f64() * 1e3 / 120.0);
        }
        let _ = p.kill();
    }
}
