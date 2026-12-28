// Throw-away: starts Smooth, puts a coloured window away and back, and prints what the screen shows.
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

unsafe extern "system" fn child(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_PAINT {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut p);
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            FillRect(dc, &r, CreateSolidBrush(COLORREF(0xff00ff)));
            r.top = r.bottom / 2;
            FillRect(dc, &r, CreateSolidBrush(COLORREF(0x00ff00)));
            let _ = EndPaint(h, &p);
            return LRESULT(0);
        }
        if m == WM_DESTROY {
            PostQuitMessage(0);
        }
        DefWindowProcW(h, m, w, l)
    }
}
const W: i32 = 96;
const H: i32 = 36;
struct Shot {
    at: f64,
    iconic: bool,
    rows: Vec<String>,
    mid: Option<(i32, i32)>,
    n: i32,
}
fn shot(c: HWND, t0: Instant) -> Shot {
    unsafe {
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let at = t0.elapsed().as_secs_f64() * 1e3;
        let iconic = IsIconic(c).as_bool();
        let dc = GetDC(None);
        let mem = CreateCompatibleDC(Some(dc));
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: sw, biHeight: -sh, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
        let old = SelectObject(mem, bmp.into());
        let _ = BitBlt(mem, 0, 0, sw, sh, Some(dc), 0, 0, SRCCOPY);
        let px = std::slice::from_raw_parts(bits as *const u32, (sw * sh) as usize);
        let kind = |x: i32, y: i32| {
            let v = px[(y * sw + x) as usize];
            let (r, g, b) = (v >> 16 & 255, v >> 8 & 255, v & 255);
            if r > 200 && b > 200 && g < 60 {
                'm'
            } else if g > 200 && r < 60 && b < 60 {
                'g'
            } else {
                '.'
            }
        };
        let mut rows = vec![];
        for j in 0..H {
            rows.push((0..W).map(|i| kind((i * 2 + 1) * sw / (2 * W), (j * 2 + 1) * sh / (2 * H))).collect());
        }
        let (mut n, mut sx, mut sy) = (0i64, 0i64, 0i64);
        for y in 0..sh {
            for x in 0..sw {
                if kind(x, y) != '.' {
                    n += 1;
                    sx += x as i64;
                    sy += y as i64;
                }
            }
        }
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, dc);
        Shot { at, iconic, rows, mid: (n > 0).then(|| ((sx / n) as i32, (sy / n) as i32)), n: n as i32 }
    }
}
fn film(c: HWND, ms: u64, pictures: bool) -> Option<(i32, i32)> {
    let t0 = Instant::now();
    let mut all = vec![];
    while t0.elapsed() < Duration::from_millis(ms) {
        all.push(shot(c, t0));
    }
    let mut last = -1000.0;
    for s in &all {
        println!("{:>6.0} ms iconic {} pixels {} middle {:?}", s.at, s.iconic, s.n, s.mid);
        if pictures && s.n > 0 && s.at - last > 70.0 && s.at < 700.0 {
            last = s.at;
            for r in &s.rows {
                println!("   |{r}|");
            }
        }
    }
    all.iter().rev().find_map(|s| s.mid)
}
fn wait(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
fn main() {
    unsafe {
        let first = std::env::args().nth(1).unwrap();
        if first == "child" {
            let hi = GetModuleHandleW(None).unwrap();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(child), hInstance: hi.into(), lpszClassName: w!("GenieChild"), hIcon: LoadIconW(None, IDI_WARNING).unwrap(), ..Default::default() });
            CreateWindowExW(Default::default(), w!("GenieChild"), w!("Genie child"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 80, 500, 360, None, None, Some(hi.into()), None).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
            return;
        }
        let mut a = ANIMATIONINFO { cbSize: 8, iMinAnimate: 1 };
        let _ = SystemParametersInfoW(SPI_SETANIMATION, 8, Some(&mut a as *mut _ as _), Default::default());
        println!("animations: {:?}", SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, Some(1 as _), SPIF_SENDCHANGE));
        let mut p = std::process::Command::new(std::env::current_exe().unwrap()).arg("child").spawn().unwrap();
        wait(1500);
        for stay in [false] {
            println!("######## stay {stay}");
            let mut s = std::process::Command::new(&first).arg("--try").env("SMOOTH_TEST", "1").envs(stay.then_some(("GENIE_STAY", "1"))).spawn().unwrap();
            wait(9000);
            let c = FindWindowW(w!("GenieChild"), None).unwrap();
            println!("genie window: {:?}  smooth ended: {:?}", FindWindowW(w!("SmoothGenie"), None), s.try_wait());
            shot(c, Instant::now()).rows.iter().for_each(|r| println!("   |{r}|"));
            for round in 0..3 {
                if round == 2 {
                    let _ = ShowWindow(c, SW_MAXIMIZE);
                    wait(1200);
                }
                println!("== round {round}: away");
                if round == 1 {
                    let _ = SetCursorPos(787, 737);
                    wait(500);
                    for f in [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP] {
                        SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32);
                    }
                } else {
                    let _ = ShowWindowAsync(c, SW_MINIMIZE);
                }
                let at = if round == 1 {
                    wait(1000);
                    None
                } else {
                    film(c, 900, round == 0)
                };
                wait(500);
                let _ = at;
                let (x, y) = (787, 737);
                println!("== click at {x} {y}");
                let _ = SetCursorPos(x, y);
                wait(400);
                for f in [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP] {
                    SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32);
                }
                film(c, 1100, round == 0);
                wait(600);
                println!("back: iconic {} front {}", IsIconic(c).as_bool(), GetForegroundWindow() == c);
                let _ = SetCursorPos(20, 20);
                wait(600);
            }
            println!("smooth ended: {:?}", s.try_wait());
            let _ = s.kill();
            wait(1000);
            let _ = ShowWindow(c, SW_RESTORE);
            wait(1000);
            let _ = ShowWindow(c, SW_RESTORE);
            wait(1000);
        }
        let _ = p.kill();
    }
}
