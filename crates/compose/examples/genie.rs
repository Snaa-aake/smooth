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
        let mut all = vec![std::process::Command::new(&me).arg("child").spawn().unwrap()];
        let _ = std::process::Command::new("explorer.exe").arg("C:\\Windows").spawn();
        let _ = std::process::Command::new(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe").args(["--no-first-run", "--user-data-dir=C:\\edgetest", "edge://version"]).spawn();
        wait(12000);
        for way in ["z"] {
            println!("######## way {way}");
            let mut s = std::process::Command::new(&first).env("SMOOTH_TEST", "1").env("GENIE_WAY", way).spawn().unwrap();
            wait(8000);
            for k in ["GenieChild", "CabinetWClass", "Chrome_WidgetWin_1"] {
                let kk = HSTRING::from(k);
                let mut h = HWND::default();
                // The one the bar knows.
                while let Ok(x) = FindWindowExW(None, Some(h), &kk, None) {
                    h = x;
                    if nest(h).0 != 0 {
                        break;
                    }
                }
                let (x, y) = nest(h);
                println!("==== {k} {h:?} at {x} {y}");
                if x == 0 {
                    continue;
                }
                let click = || {
                    let p = POINT { x, y };
                    let at = WindowFromPoint(p);
                    let mut b = [0u16; 64];
                    let n = GetClassNameW(at, &mut b);
                    println!("click lands on {at:?} {}", String::from_utf16_lossy(&b[..n as usize]));
                    let _ = SetCursorPos(x, y);
                    wait(300);
                    mouse(MOUSEEVENTF_LEFTDOWN);
                    mouse(MOUSEEVENTF_LEFTUP);
                };
                if !IsIconic(h).as_bool() && GetForegroundWindow() != h {
                    click();
                    wait(1500);
                }
                if !IsIconic(h).as_bool() {
                    click();
                    wait(2000);
                }
                println!("iconic {}", IsIconic(h).as_bool());
                click();
                let t0 = Instant::now();
                let mut shots = vec![];
                while t0.elapsed() < Duration::from_millis(1600) {
                    let t = windows::Win32::System::SystemInformation::GetTickCount64();
                    shots.push((t, IsIconic(h).as_bool(), grab()));
                }
                println!("after 1.6 s iconic {} front {}", IsIconic(h).as_bool(), GetForegroundWindow() == h);
                let _ = SetCursorPos(20, 20);
                let mut r = RECT::default();
                let _ = windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(h, windows::Win32::Graphics::Dwm::DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, 16);
                let last = shots.last().unwrap().2.clone();
                let sw = GetSystemMetrics(SM_CXSCREEN);
                let mut before = None;
                for (t, i, p) in &shots {
                    let (mut n, mut light, mut big, mut out) = (0u32, 0u64, 0u32, 0u32);
                    for y in (r.top - 24).max(0)..(r.bottom + 24).min(700) {
                        for x in (r.left - 24).max(0)..(r.right + 24).min(sw) {
                            let (a, b) = (p[(y * sw + x) as usize], last[(y * sw + x) as usize]);
                            let d = (0..3).map(|k| ((a >> (8 * k) & 255) as i32 - (b >> (8 * k) & 255) as i32).unsigned_abs()).max().unwrap();
                            let inside = x >= r.left && x < r.right && y >= r.top && y < r.bottom;
                            if inside {
                                light += (a & 255) as u64 + (a >> 8 & 255) as u64 + (a >> 16 & 255) as u64;
                                if d > 8 {
                                    n += 1;
                                }
                                if d > 60 {
                                    big += 1;
                                }
                            } else if d > 8 {
                                out += 1;
                            }
                        }
                    }
                    let area = ((r.right - r.left) * (r.bottom - r.top)) as u64 * 3;
                    let line = format!("iconic {i} differs {n} much {big} around {out} light {}", light / area);
                    if before.as_ref() != Some(&line) {
                        println!("  {t} {line}");
                        before = Some(line);
                    }
                }
                wait(500);
            }
            let _ = s.kill();
            wait(1500);
        }
        for mut c in all {
            let _ = c.kill();
        }
    }
}
unsafe fn grab() -> Vec<u32> {
    unsafe {
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let dc = GetDC(None);
        let mem = CreateCompatibleDC(Some(dc));
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: sw, biHeight: -sh, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
        let old = SelectObject(mem, bmp.into());
        let _ = BitBlt(mem, 0, 0, sw, sh, Some(dc), 0, 0, SRCCOPY);
        let v = std::slice::from_raw_parts(bits as *const u32, (sw * sh) as usize).to_vec();
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, dc);
        v
    }
}
