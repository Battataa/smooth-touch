//! Live pictures of windows that can stand at an angle, one behind the other. From basarersek's edition of Smooth.
use crate::gfx::{Gfx, Layer};
use crate::glass::{go, ui_color};
use crate::parts::Frame;
use crate::thumbs::shared;
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::UI::Composition::*;
use windows_numerics::{Matrix4x4, Vector2, Vector3};

/// A window as the window manager draws it, as a visual like any other.
struct Live {
    visual: Visual,
    id: isize,
}
impl Live {
    fn new(gfx: &Gfx, win: HWND, source: HWND, from: SIZE, to: SIZE) -> Result<Live> {
        // Without it such a picture is always flat.
        const ENABLE_3D: u32 = 0x400_0000;
        let whole = |s: SIZE| RECT { left: 0, top: 0, right: s.cx, bottom: s.cy };
        let p = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
            rcDestination: whole(to),
            rcSource: whole(from),
            opacity: 255,
            fVisible: true.into(),
            ..Default::default()
        };
        let (Some(make), Some(device)) = (shared(), gfx.device()) else { return Err(E_NOINTERFACE.into()) };
        let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
        unsafe {
            make(win, source, 2, &p, device.as_raw(), &mut v, &mut id).ok()?;
            let visual = if v.is_null() { Err(E_NOINTERFACE.into()) } else { IUnknown::from_raw(v).cast::<Visual>() };
            if visual.is_err() {
                let _ = DwmUnregisterThumbnail(id);
            }
            Ok(Live { visual: visual?, id })
        }
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.id);
        }
    }
}
fn size_of(win: HWND, source: HWND) -> Result<SIZE> {
    unsafe {
        let id = DwmRegisterThumbnail(win, source)?;
        let size = DwmQueryThumbnailSourceSize(id);
        let _ = DwmUnregisterThumbnail(id);
        size.and_then(|s| if s.cx > 0 && s.cy > 0 { Ok(s) } else { Err(E_FAIL.into()) })
    }
}

/// The room the cards stand in, seen from `distance` in front of `centre`.
pub struct Deck {
    pub visual: ContainerVisual,
}
impl Deck {
    pub fn new(gfx: &Gfx, centre: (f32, f32), distance: f32) -> Result<Deck> {
        let visual = gfx.compositor.CreateContainerVisual()?;
        let far = Matrix4x4 { M34: -1.0 / distance, ..Matrix4x4::translation(0.0, 0.0, 0.0) };
        visual.SetTransformMatrix(Matrix4x4::translation(-centre.0, -centre.1, 0.0) * far * Matrix4x4::translation(centre.0, centre.1, 0.0))?;
        Ok(Deck { visual })
    }
    pub fn raise(&self, c: &Card) -> Result<()> {
        self.remove(c);
        self.visual.Children()?.InsertAtTop(&c.visual)
    }
    pub fn remove(&self, c: &Card) {
        if c.visual.Parent().is_ok() {
            let _ = self.visual.Children().and_then(|k| k.Remove(&c.visual));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: (f32, f32),
    pub z: f32,
    pub turn: f32,
    pub shade: f32,
    pub alpha: f32,
}

pub struct Card {
    visual: ContainerVisual,
    shade: SpriteVisual,
    outline: Frame,
    fills: Rect,
    radius: f32,
    /// What is seen when there is no picture of the window.
    pub back: Layer,
    size: (f32, f32),
    _live: Option<Live>,
}
impl Card {
    pub fn new(gfx: &std::rc::Rc<Gfx>, win: isize, source: isize, size: (f32, f32), radius: f32, line: (f32, Color)) -> Result<Card> {
        let c = &gfx.compositor;
        let whole = Vector2 { X: size.0, Y: size.1 };
        let visual = c.CreateContainerVisual()?;
        visual.SetSize(whole)?;
        visual.SetCenterPoint(Vector3 { X: size.0 / 2.0, Y: size.1 / 2.0, Z: 0.0 })?;
        visual.SetRotationAxis(Vector3 { X: 0.0, Y: 1.0, Z: 0.0 })?;
        let back = gfx.layer()?;
        let kids = visual.Children()?;
        kids.InsertAtTop(&back.visual)?;
        let (win, source) = (HWND(win as _), HWND(source as _));
        let mut fills = rect(0.0, 0.0, size.0, size.1);
        let live = size_of(win, source).ok().and_then(|s| {
            let k = (size.0 / s.cx as f32).min(size.1 / s.cy as f32).min(1.0);
            let q = fills.center((s.cx as f32 * k).round().max(1.0), (s.cy as f32 * k).round().max(1.0));
            let q = rect(q.x.round(), q.y.round(), q.w, q.h);
            let l = Live::new(gfx, win, source, s, SIZE { cx: q.w as i32, cy: q.h as i32 }).ok()?;
            l.visual.SetOffset(Vector3 { X: q.x, Y: q.y, Z: 0.0 }).ok()?;
            fills = q;
            Some(l)
        });
        if let Some(l) = &live {
            kids.InsertAtTop(&l.visual)?;
        }
        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.SetOffset(Vector2 { X: fills.x, Y: fills.y })?;
        geo.SetSize(Vector2 { X: fills.w, Y: fills.h })?;
        let q = radius.min(fills.w / 2.0).min(fills.h / 2.0);
        geo.SetCornerRadius(Vector2 { X: q, Y: q })?;
        visual.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let shade = c.CreateSpriteVisual()?;
        shade.SetSize(whole)?;
        shade.SetBrush(&c.CreateColorBrushWithColor(ui_color(Color::BLACK))?)?;
        kids.InsertAtTop(&shade)?;
        let outline = Frame::new(gfx, size, line.0, line.1)?;
        kids.InsertAtTop(&outline.visual)?;
        Ok(Card { visual, shade, outline, fills, radius, back, size, _live: live })
    }
    /// At once without a spring.
    pub fn go(&self, p: Pose, on: Option<Spring>) -> Result<()> {
        let to = |name, v| go(&self.visual, name, None, v, on, Duration::ZERO);
        to(h!("Offset.X"), p.at.0 - self.size.0 / 2.0)?;
        to(h!("Offset.Y"), p.at.1 - self.size.1 / 2.0)?;
        to(h!("Offset.Z"), p.z)?;
        to(h!("RotationAngleInDegrees"), p.turn)?;
        to(h!("Opacity"), p.alpha)?;
        go(&self.shade, h!("Opacity"), None, p.shade, on, Duration::ZERO)
    }
    pub fn mark(&self, on: bool, time: Duration) -> Result<()> {
        if on {
            self.outline.go(self.fills, self.radius, None, time)
        } else {
            self.outline.hide(time)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn our_compositor_takes_pictures_of_windows() {
        use windows::Win32::System::WinRT::*;
        let queue = DispatcherQueueOptions { dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        assert!(Gfx::new().unwrap().device().is_some());
    }
}
