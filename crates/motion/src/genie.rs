//! A window that is drawn into its icon like a cloth into a bottle.
use smooth_shapes::Rect;

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Where the line at the height `v` of the window (0 its top, 1 its bottom) is at the moment `t`:
/// left end, right end, height. At 0 the window is in its place, at 1 all of it is in the icon.
pub fn line(win: Rect, icon: Rect, t: f32, v: f32) -> (f32, f32, f32) {
    // Below or above makes no difference but the direction.
    let up = icon.cy() < win.cy();
    let turn = |y: f32| if up { -y } else { y };
    let (far, near) = if up { (turn(win.bottom()), turn(win.y)) } else { (win.y, win.bottom()) };
    let goal = turn(icon.cy());
    let v = if up { 1.0 - v } else { v };
    // First the near end reaches for the icon, and then the rest follows it.
    let (reach, follow) = (ease(t / 0.55), ease((t - 0.18) / 0.82));
    let y = mix(mix(far, goal, follow), mix(near, goal, reach), v);
    // How narrow it is only depends on how close to the icon it is.
    let close = ease((y - far) / (goal - far).max(1.0)) * ease(t / 0.45);
    (mix(win.x, icon.x, close), mix(win.right(), icon.right(), close), turn(y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_shapes::rect;
    #[test]
    fn begins_as_the_window_and_ends_in_the_icon() {
        let win = rect(100.0, 100.0, 800.0, 500.0);
        for icon in [rect(700.0, 1000.0, 24.0, 24.0), rect(700.0, 10.0, 24.0, 24.0), rect(10.0, 560.0, 24.0, 24.0)] {
            for v in [0.0, 0.3, 1.0] {
                assert_eq!(line(win, icon, 0.0, v), (100.0, 900.0, 100.0 + 500.0 * v));
                let (l, r, y) = line(win, icon, 1.0, v);
                assert!((l - icon.x).abs() < 0.1 && (r - icon.right()).abs() < 0.1 && (y - icon.cy()).abs() < 0.1, "{l} {r} {y}");
            }
            for i in 0..=100 {
                let t = i as f32 / 100.0;
                let mut before = f32::MIN;
                for k in 0..=40 {
                    let (l, r, y) = line(win, icon, t, k as f32 / 40.0);
                    assert!(y >= before - 0.01 && r > l, "in order and never inside out");
                    assert!(l >= win.x.min(icon.x) - 0.1 && r <= win.right().max(icon.right()) + 0.1);
                    before = y;
                }
            }
        }
    }
}
