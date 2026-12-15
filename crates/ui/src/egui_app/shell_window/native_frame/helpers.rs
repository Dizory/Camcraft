#![allow(unsafe_code)]

//! Win32 caption and sizing helpers for the custom application frame.
//!
//! Provenance: adapted with recorded permission from SolidCraft
//! `apps/solidcraft/src/native_frame.rs` at
//! `f6c96216790db2919f160f531981975550bf5c6c`, under Apache-2.0
//! (SolidCraft is MIT OR Apache-2.0).

use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    ScreenToClient,
};
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, GetSystemMetricsForDpi,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETAUTOHIDEBAREX, APPBARDATA, SHAppBarMessage,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetClientRect, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect,
    HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTLEFT, HTMAXBUTTON, HTRIGHT, HTTOP,
    HTTOPLEFT, HTTOPRIGHT, IsIconic, IsZoomed, SM_CXPADDEDBORDER, SM_CXSIZEFRAME, TITLEBARINFOEX,
    WINDOWPLACEMENT, WS_THICKFRAME,
};

use camcraft_ui_kit::window_chrome::caption::{self, CaptionHit, PxRect};

use super::frame::window_id;
use super::hit::{AutoHideEdges, resize_border_px, resize_hit, shrink_for_auto_hide};

pub(super) fn screen_point(lparam: LPARAM) -> (i32, i32) {
    (
        i32::from(lparam as u16 as i16),
        i32::from((lparam >> 16) as u16 as i16),
    )
}

pub(super) fn client_point(hwnd: HWND, x: i32, y: i32) -> Option<(i32, i32)> {
    let mut point = POINT { x, y };
    let mut client = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let known =
        unsafe { ScreenToClient(hwnd, &mut point) != 0 && GetClientRect(hwnd, &mut client) != 0 };
    (known && point.x >= 0 && point.y >= 0 && point.x < client.right && point.y < client.bottom)
        .then_some((point.x, point.y))
}

pub(super) fn report_press(hwnd: HWND, lparam: LPARAM) {
    let (x, y) = screen_point(lparam);
    if let Some((x, y)) = client_point(hwnd, x, y) {
        caption::pressed(window_id(hwnd), x, y);
    }
}

pub(super) fn watch_for_leave(hwnd: HWND) {
    let mut track = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE | TME_NONCLIENT,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    // SAFETY: a complete TRACKMOUSEEVENT for the live window.
    unsafe {
        TrackMouseEvent(&mut track);
    }
}

pub(super) fn report_title_bar(hwnd: HWND, info: &mut TITLEBARINFOEX) {
    let Some((bar, Some(maximize))) = caption::title_bar(window_id(hwnd)) else {
        return;
    };
    let screen = |rect: PxRect| {
        let mut first = POINT {
            x: rect.min_x,
            y: rect.min_y,
        };
        let mut last = POINT {
            x: rect.max_x,
            y: rect.max_y,
        };
        unsafe {
            ClientToScreen(hwnd, &mut first);
            ClientToScreen(hwnd, &mut last);
        }
        RECT {
            left: first.x,
            top: first.y,
            right: last.x,
            bottom: last.y,
        }
    };
    let width = maximize.max_x - maximize.min_x;
    let beside = |offset: i32| {
        PxRect::new(
            maximize.min_x + offset,
            maximize.min_y,
            maximize.max_x + offset,
            maximize.max_y,
        )
    };
    info.rcTitleBar = screen(bar);
    info.rgrect[2] = screen(beside(-width));
    info.rgrect[3] = screen(maximize);
    info.rgrect[5] = screen(beside(width));
}

pub(super) fn caption_code(hit: CaptionHit) -> Option<u32> {
    match hit {
        CaptionHit::Drag => Some(HTCAPTION),
        CaptionHit::MaximizeButton => Some(HTMAXBUTTON),
        CaptionHit::Client | CaptionHit::Outside => None,
    }
}

pub(super) fn framed_size(
    client: Option<(i32, i32)>,
    frame: Option<(i32, i32, i32)>,
) -> Option<SIZE> {
    let ((width, height), (left, right, bottom)) = (client?, frame?);
    Some(SIZE {
        cx: width + left + right,
        cy: height + bottom,
    })
}

pub(super) fn side_frame(hwnd: HWND, dpi: u32) -> Option<(i32, i32, i32)> {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 100,
        bottom: 100,
    };
    let ok = unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        AdjustWindowRectExForDpi(&mut rect, style, 0, ex_style, dpi)
    };
    (ok != 0).then_some((-rect.left, rect.right - 100, rect.bottom - 100))
}

pub(super) fn leave_auto_hide_taskbar_reachable(hwnd: HWND, client: &mut RECT) {
    let (zoomed, monitor) = unsafe {
        (
            IsZoomed(hwnd) != 0,
            MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
        )
    };
    if !zoomed || monitor.is_null() {
        return;
    }
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return;
    }
    let auto_hide = |edge| unsafe {
        let mut data: APPBARDATA = std::mem::zeroed();
        data.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
        data.uEdge = edge;
        data.rc = info.rcMonitor;
        SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut data) != 0
    };
    let edges = AutoHideEdges {
        left: auto_hide(ABE_LEFT),
        top: auto_hide(ABE_TOP),
        right: auto_hide(ABE_RIGHT),
        bottom: auto_hide(ABE_BOTTOM),
    };
    let (left, top, right, bottom) = shrink_for_auto_hide(
        (client.left, client.top, client.right, client.bottom),
        edges,
    );
    *client = RECT {
        left,
        top,
        right,
        bottom,
    };
}

pub(super) fn resizable(hwnd: HWND) -> bool {
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        style & WS_THICKFRAME != 0 && IsZoomed(hwnd) == 0 && IsIconic(hwnd) == 0
    }
}

pub(super) fn snapped(hwnd: HWND) -> bool {
    let mut window = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let normal = unsafe {
        let mut placement: WINDOWPLACEMENT = std::mem::zeroed();
        placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        if GetWindowPlacement(hwnd, &mut placement) == 0 || GetWindowRect(hwnd, &mut window) == 0 {
            return false;
        }
        placement.rcNormalPosition
    };
    differs_in_size(window, normal)
}

fn differs_in_size(first: RECT, second: RECT) -> bool {
    (first.right - first.left, first.bottom - first.top)
        != (second.right - second.left, second.bottom - second.top)
}

pub(super) fn client_size(hwnd: HWND) -> Option<(i32, i32)> {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    (unsafe { GetClientRect(hwnd, &mut rect) } != 0)
        .then_some((rect.right - rect.left, rect.bottom - rect.top))
}

fn border_px(hwnd: HWND) -> f32 {
    let (dpi, metric) = unsafe {
        let dpi = GetDpiForWindow(hwnd);
        (
            dpi,
            GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi)
                + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi),
        )
    };
    let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
    if metric > 0 {
        metric as f32
    } else {
        resize_border_px(scale)
    }
}

pub(super) fn border_hit(hwnd: HWND, x: i32, y: i32) -> Option<u32> {
    if !resizable(hwnd) {
        return None;
    }
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return None;
    }
    border_hit_code(rect, x, y, border_px(hwnd))
}

pub(super) fn border_hit_code(rect: RECT, x: i32, y: i32, edge: f32) -> Option<u32> {
    corner_code(rect, x, y, edge).or_else(|| top_border_code(rect, x, y, edge))
}

fn top_border_code(rect: RECT, x: i32, y: i32, edge: f32) -> Option<u32> {
    if (y - rect.top) as f32 >= edge {
        return None;
    }
    let window = egui::Rect::from_min_max(
        egui::pos2(rect.left as f32, rect.top as f32),
        egui::pos2(rect.right as f32, rect.bottom as f32),
    );
    resize_hit(window, egui::pos2(x as f32, y as f32), edge).map(hit_code)
}

fn corner_code(rect: RECT, x: i32, y: i32, edge: f32) -> Option<u32> {
    use egui::ResizeDirection::{NorthEast, NorthWest, SouthEast, SouthWest};
    let window = egui::Rect::from_min_max(
        egui::pos2(rect.left as f32, rect.top as f32),
        egui::pos2(rect.right as f32, rect.bottom as f32),
    );
    match resize_hit(window, egui::pos2(x as f32, y as f32), edge)? {
        direction @ (NorthWest | NorthEast | SouthWest | SouthEast) => Some(hit_code(direction)),
        _ => None,
    }
}

fn hit_code(direction: egui::ResizeDirection) -> u32 {
    use egui::ResizeDirection::*;
    match direction {
        North => HTTOP,
        South => HTBOTTOM,
        West => HTLEFT,
        East => HTRIGHT,
        NorthWest => HTTOPLEFT,
        NorthEast => HTTOPRIGHT,
        SouthWest => HTBOTTOMLEFT,
        SouthEast => HTBOTTOMRIGHT,
    }
}
