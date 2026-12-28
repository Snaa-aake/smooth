// Throw-away: starts Smooth, puts a coloured window away and back, and prints what the screen shows.
#![allow(warnings)]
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
    edge: (usize, usize),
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
        let row: Vec<char> = (0..sw).map(|x| kind(x, 200)).collect();
        let edge = (row.iter().position(|c| *c != '.').unwrap_or(0), row.iter().rposition(|c| *c != '.').unwrap_or(0));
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
        Shot { at, iconic, rows, mid: (n > 0).then(|| ((sx / n) as i32, (sy / n) as i32)), n: n as i32, edge }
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
        println!("{:>6.0} ms iconic {} pixels {} middle {:?} edge {:?}", s.at, s.iconic, s.n, s.mid, s.edge);
        if pictures && s.n > 0 && s.at - last > 20.0 && s.at < 700.0 {
            last = s.at;
            for r in &s.rows {
                println!("   |{r}|");
            }
        }
    }
    all.iter().rev().find_map(|s| s.mid)
}
fn mouse(f: MOUSE_EVENT_FLAGS) {
    unsafe {
        SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32);
    }
}
fn nest(h: HWND) -> (i32, i32) {
    let t = std::fs::read_to_string(std::env::temp_dir().join("nests.txt")).unwrap_or_default();
    let l = t.lines().map(|l| l.split(' ').map(|n| n.parse::<isize>().unwrap()).collect::<Vec<_>>()).find(|l| l[0] == h.0 as isize);
    l.map_or((0, 0), |l| (l[1] as i32, l[2] as i32))
}
fn count() -> i32 {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let mut b = [0u16; 32];
            let n = GetClassNameW(h, &mut b);
            if String::from_utf16_lossy(&b[..n as usize]) == "CabinetWClass" {
                *(l.0 as *mut i32) += 1;
            }
        }
        true.into()
    }
    let mut n = 0;
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut n as *mut _ as isize));
    }
    n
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
        let _ = SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, Some(1 as _), SPIF_SENDCHANGE);
        let me = std::env::current_exe().unwrap();
        let dir = std::env::temp_dir().join("many");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for i in 0..18 {
            let f = dir.join(format!("app{i:02}.exe"));
            std::fs::copy(&me, &f).unwrap();
            all.push(std::process::Command::new(&f).arg("child").spawn().unwrap());
            wait(150);
        }
        let mut s = std::process::Command::new(&first).arg("--try").env("SMOOTH_TEST", "1").spawn().unwrap();
        wait(9000);
        let spots = || -> Vec<(String, String, i32, i32)> {
            let t = std::fs::read_to_string(std::env::temp_dir().join("spots.txt")).unwrap_or_default();
            t.lines()
                .map(|l| {
                    let v: Vec<&str> = l.split('|').collect();
                    (v[0].into(), v[1].into(), v[2].parse().unwrap(), v[3].parse().unwrap())
                })
                .collect()
        };
        let tell = |what: &str| {
            println!("== {what}");
            for k in ["bar", "pop"] {
                println!("  {k}: {}", spots().iter().filter(|x| x.0 == k).map(|x| x.1.clone()).collect::<Vec<_>>().join(" "));
            }
        };
        let drag = |from: (i32, i32), to: (i32, i32)| {
            let _ = SetCursorPos(from.0, from.1);
            wait(300);
            mouse(MOUSEEVENTF_LEFTDOWN);
            wait(100);
            for i in 1..=20 {
                let _ = SetCursorPos(from.0 + (to.0 - from.0) * i / 20, from.1 + (to.1 - from.1) * i / 20);
                mouse(MOUSEEVENTF_MOVE);
                wait(25);
            }
            wait(400);
            tell("held");
            mouse(MOUSEEVENTF_LEFTUP);
            wait(900);
        };
        tell("start");
        let more = spots().iter().rfind(|x| x.0 == "bar").cloned().unwrap();
        println!("more {more:?}");
        let _ = SetCursorPos(more.2, more.3);
        wait(300);
        mouse(MOUSEEVENTF_LEFTDOWN);
        mouse(MOUSEEVENTF_LEFTUP);
        wait(1500);
        tell("open");
        let pop: Vec<_> = spots().into_iter().filter(|x| x.0 == "pop").collect();
        if pop.len() > 3 {
            drag((pop[0].2, pop[0].3), (pop[2].2, pop[2].3));
            tell("first to third in the panel");
            let bar: Vec<_> = spots().into_iter().filter(|x| x.0 == "bar").collect();
            drag((pop[1].2, pop[1].3), (bar[3].2, bar[3].3));
            tell("second of the panel to the third app of the bar");
        }
        println!("smooth ended: {:?}", s.try_wait());
        let _ = s.kill();
        for mut c in all {
            let _ = c.kill();
        }
    }
}
