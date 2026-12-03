use gpui_kit::{App, Pixels, Point, Window, point, px};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, HWND_TOPMOST, SET_WINDOW_POS_FLAGS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOSIZE,
    SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos, WS_POPUP,
};

use super::Spot;
use crate::placement::{Area, pixel_size};

/// No height animation on Windows.
#[derive(Clone, Copy)]
pub struct Shape;

impl Shape {
    pub fn set_fraction(&self, _: f64) {}
    pub fn raise(&self) {}
}

pub fn animate_open(_: &Window) -> Option<Shape> {
    None
}

// GPUI creates popups with an overlapped style whose minimum height includes a caption, so
// the window is turned into a plain popup and given its exact size and place natively.
// Must run outside an app update: resizing makes GPUI paint synchronously
pub fn show_at(hwnd: HWND, spot: &Spot) {
    let screen = monitor_area(spot.at);
    let keep_focus = if spot.activate {
        SET_WINDOW_POS_FLAGS(0)
    } else {
        SWP_NOACTIVATE
    };
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_STYLE, WS_POPUP.0 as _);
        let _ = SetWindowPos(
            hwnd,
            None,
            spot.at.0,
            spot.at.1,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        let size = pixel_size(spot.logical_size, GetDpiForWindow(hwnd));
        let (x, y) = (spot.origin)(spot.at, size, screen);
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            size.0,
            size.1,
            keep_focus | SWP_SHOWWINDOW,
        );
    }
}

/// GPUI opens windows at the top-left; `show_at` moves them to the spot afterwards.
pub fn opening_origin(_: &App, _: &Spot) -> Point<Pixels> {
    point(px(0.), px(0.))
}

/// Factor from cursor coordinates (physical pixels) to GPUI's logical ones.
pub fn cursor_scale(window: &Window) -> f32 {
    window.scale_factor()
}

pub fn handle_of(window: &Window) -> Option<HWND> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(HWND(handle.hwnd.get() as *mut _)),
        _ => None,
    }
}

/// Screen position of the window's client origin, which native popups measure from.
pub fn client_origin(hwnd: HWND) -> (i32, i32) {
    let mut origin = POINT::default();
    let _ = unsafe { ClientToScreen(hwnd, &mut origin) };
    (origin.x, origin.y)
}

fn monitor_area(at: (i32, i32)) -> Area {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let monitor = unsafe { MonitorFromPoint(POINT { x: at.0, y: at.1 }, MONITOR_DEFAULTTONEAREST) };
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return Area {
            left: i32::MIN / 2,
            top: i32::MIN / 2,
            right: i32::MAX / 2,
            bottom: i32::MAX / 2,
        };
    }
    let work = info.rcWork;
    Area {
        left: work.left,
        top: work.top,
        right: work.right,
        bottom: work.bottom,
    }
}
