//! Draws a window, even a minimised one, as a cloth on its way into an icon.
use crate::thumbs::{shared, ENABLE_3D};
use smooth_motion::genie::line;
use smooth_shapes::Rect;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows_numerics::Matrix4x4;

/// Each is a trapezium, so there is no need for many of them.
const STRIPS: usize = 36;
/// Keep the picture as it is, whatever the window does. In no documentation.
const FREEZE: u32 = 0x10_0000;

pub struct Stage {
    win: HWND,
    dev: IDCompositionDesktopDevice,
    host: IDCompositionVisual2,
    _target: IDCompositionTarget,
}
pub struct Cloth {
    pub size: (f32, f32),
    /// One more in one piece, which does not change any more.
    still: Option<(isize, IDCompositionVisual2)>,
    strips: Vec<(isize, IDCompositionVisual2, IDCompositionMatrixTransform3D)>,
}

impl Stage {
    /// `win`: covers a screen and shows nothing else.
    pub fn new(win: isize) -> Result<Stage> {
        unsafe {
            let win = HWND(win as _);
            let dev: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
            let _target = dev.CreateTargetForHwnd(win, true)?;
            let host = dev.CreateVisual()?;
            _target.SetRoot(&host)?;
            Ok(Stage { win, dev, host, _target })
        }
    }
    /// Take the picture of a window. Nothing is on show before the first `pose`. `back`: `hold` will be needed.
    pub fn take(&self, source: isize, back: bool) -> Option<Cloth> {
        let mut c = Cloth { size: (0.0, 0.0), still: None, strips: vec![] };
        let all = self.cut(source, back, &mut c);
        if all.is_none() {
            self.drop(c);
            return None;
        }
        Some(c)
    }
    fn cut(&self, source: isize, back: bool, c: &mut Cloth) -> Option<()> {
        let source = HWND(source as _);
        unsafe {
            let plain = DwmRegisterThumbnail(self.win, source).ok()?;
            let size = DwmQueryThumbnailSourceSize(plain).unwrap_or_default();
            let _ = DwmUnregisterThumbnail(plain);
            if size.cx < 8 || size.cy < 8 {
                return None;
            }
            c.size = (size.cx as f32, size.cy as f32);
            let whole = RECT { left: 0, top: 0, right: size.cx, bottom: size.cy };
            // No source: it would count from the invisible edge of the window, and all of it is what comes without.
            let p = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY | ENABLE_3D,
                rcDestination: whole,
                opacity: 255,
                fVisible: true.into(),
                ..Default::default()
            };
            let f = shared()?;
            if back {
                // Each one that is frozen takes as long as a picture of the screen, so there is only one.
                let q = DWM_THUMBNAIL_PROPERTIES { dwFlags: p.dwFlags | FREEZE, ..p };
                let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
                if f(self.win, source, 2, &q, self.dev.as_raw(), &mut v, &mut id).is_ok() && !v.is_null() {
                    c.still = IUnknown::from_raw(v).cast().ok().map(|v| (id, v));
                    if c.still.is_none() {
                        let _ = DwmUnregisterThumbnail(id);
                    }
                }
            }
            for i in 0..STRIPS {
                let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
                f(self.win, source, 2, &p, self.dev.as_raw(), &mut v, &mut id).ok().ok()?;
                if v.is_null() {
                    let _ = DwmUnregisterThumbnail(id);
                    return None;
                }
                let v = IUnknown::from_raw(v);
                match self.strip(&v, c.size, i) {
                    Ok((page, m)) => c.strips.push((id, page, m)),
                    Err(_) => {
                        let _ = DwmUnregisterThumbnail(id);
                        return None;
                    }
                }
            }
            Some(())
        }
    }
    fn strip(&self, v: &IUnknown, size: (f32, f32), i: usize) -> Result<(IDCompositionVisual2, IDCompositionMatrixTransform3D)> {
        unsafe {
            let v: IDCompositionVisual2 = v.cast()?;
            let clip = self.dev.CreateRectangleClip()?;
            clip.SetLeft2(0.0)?;
            clip.SetRight2(size.0)?;
            clip.SetTop2(size.1 * i as f32 / STRIPS as f32)?;
            clip.SetBottom2(size.1 * (i + 1) as f32 / STRIPS as f32)?;
            let cut = self.dev.CreateVisual()?;
            cut.SetClip(&clip)?;
            cut.AddVisual(&v, false, None)?;
            let page = self.dev.CreateVisual()?;
            let m = self.dev.CreateMatrixTransform3D()?;
            page.SetEffect(&m)?;
            page.SetBorderMode(DCOMPOSITION_BORDER_MODE_HARD)?;
            page.AddVisual(&cut, false, None)?;
            Ok((page, m))
        }
    }
    /// `t`: 0 in its place, 1 in the icon. Both places are in pixels of our window.
    pub fn pose(&self, c: &Cloth, win: Rect, icon: Rect, t: f32) -> Result<()> {
        let n = STRIPS as f32;
        unsafe {
            for (i, (_, page, m)) in c.strips.iter().enumerate() {
                let a = line(win, icon, t, i as f32 / n);
                let b = line(win, icon, t, (i + 1) as f32 / n);
                m.SetMatrix(&trapezium(c.size.0, (c.size.1 * i as f32 / n, c.size.1 * (i + 1) as f32 / n), a, b))?;
                // Adding again what is there does nothing but return an error.
                let _ = self.host.AddVisual(page, false, None);
            }
            self.dev.Commit()
        }
    }
    /// It lies in its place, and from now on it is a picture only. A window that comes back is empty at first, and the
    /// strips would show that.
    pub fn hold(&self, c: &Cloth, win: Rect) -> Result<()> {
        let Some((_, v)) = &c.still else { return Ok(()) };
        unsafe {
            v.SetOffsetX2(win.x)?;
            v.SetOffsetY2(win.y)?;
            for (_, page, _) in &c.strips {
                let _ = self.host.RemoveVisual(page);
            }
            self.host.AddVisual(v, false, None)?;
            self.dev.Commit()
        }
    }
    pub fn drop(&self, c: Cloth) {
        unsafe {
            if let Some((id, v)) = &c.still {
                let _ = self.host.RemoveVisual(v);
                let _ = DwmUnregisterThumbnail(*id);
            }
            for (id, page, _) in &c.strips {
                let _ = self.host.RemoveVisual(page);
                let _ = DwmUnregisterThumbnail(*id);
            }
            let _ = self.dev.Commit();
        }
    }
}

/// Puts the box `w` wide between two heights onto the figure between the lines `a` and `b`.
fn trapezium(w: f32, (top, bottom): (f32, f32), a: (f32, f32, f32), b: (f32, f32, f32)) -> Matrix4x4 {
    let h = bottom - top;
    let (wide, narrow) = ((a.1 - a.0).max(0.5), (b.1 - b.0).max(0.5));
    // What is further away is smaller: at the lower line everything is divided by this.
    let far = wide / narrow;
    let slope = |from: f32, to: f32| {
        let k = (to * far - from) / h;
        (k, from - top * k)
    };
    let ((xy, x0), (yy, y0)) = (slope(a.0, b.0), slope(a.2, b.2));
    let wy = (far - 1.0) / h;
    Matrix4x4 { M11: wide / w, M12: 0.0, M13: 0.0, M14: 0.0, M21: xy, M22: yy, M23: 0.0, M24: wy, M31: 0.0, M32: 0.0, M33: 1.0, M34: 0.0, M41: x0, M42: y0, M43: 0.0, M44: 1.0 - top * wy }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corners_meet() {
        let (a, b) = ((10.0, 110.0, 50.0), (40.0, 80.0, 90.0));
        let m = trapezium(200.0, (30.0, 60.0), a, b);
        for (x, y, to) in [(0.0, 30.0, (10.0, 50.0)), (200.0, 30.0, (110.0, 50.0)), (0.0, 60.0, (40.0, 90.0)), (200.0, 60.0, (80.0, 90.0))] {
            let w = y * m.M24 + m.M44;
            let p = ((x * m.M11 + y * m.M21 + m.M41) / w, (y * m.M22 + m.M42) / w);
            assert!((p.0 - to.0).abs() < 0.01 && (p.1 - to.1).abs() < 0.01, "{p:?} {to:?}");
        }
    }
}
