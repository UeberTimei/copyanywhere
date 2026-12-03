use gpui_kit::{App, Pixels, Point, Window, point, px};

use super::Spot;
use crate::placement::Area;

/// Stands in for the native window handle: GPUI places windows itself here.
pub struct Handle;

pub fn handle_of(_: &Window) -> Option<Handle> {
    Some(Handle)
}

pub fn show_at(_: Handle, _: &Spot) {}

/// The menu is placed against the anchor window, which opens at the screen origin.
pub fn client_origin(_: Handle) -> (i32, i32) {
    (0, 0)
}

/// A native window whose height can be changed with its top edge fixed, to grow it open and shrink it shut.
#[cfg(target_os = "macos")]
#[derive(Clone, Copy)]
pub struct Shape {
    ns_window: usize,
    frame: Rect,
}

#[cfg(target_os = "macos")]
#[derive(Clone, Copy)]
#[repr(C)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

// SAFETY: Rect has the layout and encoding of CGRect.
#[cfg(target_os = "macos")]
unsafe impl objc2::Encode for Rect {
    const ENCODING: objc2::Encoding = objc2::Encoding::Struct(
        "CGRect",
        &[
            objc2::Encoding::Struct(
                "CGPoint",
                &[objc2::Encoding::Double, objc2::Encoding::Double],
            ),
            objc2::Encoding::Struct(
                "CGSize",
                &[objc2::Encoding::Double, objc2::Encoding::Double],
            ),
        ],
    );
}

#[cfg(target_os = "macos")]
impl Shape {
    /// Puts the window above every other app's normal windows.
    pub fn raise(&self) {
        use objc2::msg_send;
        use objc2::runtime::AnyObject;

        // SAFETY: the window is alive right after it was shown; orderFrontRegardless exists on NSWindow.
        unsafe {
            let _: () = msg_send![self.ns_window as *mut AnyObject, orderFrontRegardless];
        }
    }

    /// Shows `fraction` (0..=1) of the window's full height, hanging from its top edge.
    pub fn set_fraction(&self, fraction: f64) {
        use objc2::msg_send;
        use objc2::runtime::{AnyObject, Bool};

        let full = self.frame;
        // whole points only: a fractional edge shimmers while it moves
        let h = (full.h * fraction).round().max(1.0);
        let frame = Rect {
            y: full.y + full.h - h,
            h,
            ..full
        };
        // SAFETY: the caller checked the window is alive; setFrame:display: exists on NSWindow.
        unsafe {
            let _: () =
                msg_send![self.ns_window as *mut AnyObject, setFrame: frame, display: Bool::NO];
        }
    }
}

/// Collapses the window to a sliver so it can grow open once shown (macOS only).
#[cfg(target_os = "macos")]
pub fn animate_open(window: &Window) -> Option<Shape> {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// NSWindowAnimationBehaviorNone: the growth is the only animation.
    const NONE: isize = 2;
    /// NSFloatingWindowLevel
    const FLOATING: isize = 3;
    // Window also has an inherent window_handle() returning gpui's handle, so name the trait.
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return None;
    };
    let view = appkit.ns_view.as_ptr().cast::<AnyObject>();
    // SAFETY: ns_view is the live NSView of this window; the selectors exist on AppKit.
    let shape = unsafe {
        let ns_window: *mut AnyObject = msg_send![view, window];
        if ns_window.is_null() {
            return None;
        }
        let _: () = msg_send![ns_window, setAnimationBehavior: NONE];
        let _: () = msg_send![ns_window, setLevel: FLOATING];
        let frame: Rect = msg_send![ns_window, frame];
        Shape {
            ns_window: ns_window as usize,
            frame,
        }
    };
    shape.set_fraction(0.0);
    Some(shape)
}

#[cfg(not(target_os = "macos"))]
#[derive(Clone, Copy)]
pub struct Shape;

#[cfg(not(target_os = "macos"))]
impl Shape {
    pub fn set_fraction(&self, _: f64) {}
    pub fn raise(&self) {}
}

#[cfg(not(target_os = "macos"))]
pub fn animate_open(_: &Window) -> Option<Shape> {
    None
}

/// Cursor coordinates are already logical here.
pub fn cursor_scale(_: &Window) -> f32 {
    1.0
}

/// Where the window opens: GPUI cannot move a window once it exists, so it is placed up front.
pub fn opening_origin(cx: &App, spot: &Spot) -> Point<Pixels> {
    let screen = cx
        .displays()
        .iter()
        .map(|display| {
            let bounds = display.bounds();
            let (left, top) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            Area {
                left: left as i32,
                top: top as i32,
                right: (left + f32::from(bounds.size.width)) as i32,
                bottom: (top + f32::from(bounds.size.height)) as i32,
            }
        })
        .find(|area| holds(area, spot.at))
        .unwrap_or(Area {
            left: i32::MIN / 2,
            top: i32::MIN / 2,
            right: i32::MAX / 2,
            bottom: i32::MAX / 2,
        });
    let size = (
        spot.logical_size.0.round() as i32,
        spot.logical_size.1.round() as i32,
    );
    let (x, y) = (spot.origin)(spot.at, size, screen);
    point(px(x as f32), px(y as f32))
}

fn holds(area: &Area, at: (i32, i32)) -> bool {
    (area.left..area.right).contains(&at.0) && (area.top..area.bottom).contains(&at.1)
}
