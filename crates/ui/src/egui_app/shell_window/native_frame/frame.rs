#![allow(unsafe_code)]

//! One Windows window procedure for the custom application frame.
//!
//! Provenance: adapted with recorded permission from SolidCraft
//! `apps/solidcraft/src/native_frame.rs` at
//! `f6c96216790db2919f160f531981975550bf5c6c`, under Apache-2.0
//! (SolidCraft is MIT OR Apache-2.0). CamCraft keeps the main-window frame,
//! caption hit test, snapping, DPI scaling, and auto-hide taskbar adjustment.

use std::sync::{Mutex, MutexGuard, PoisonError};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, SIZE, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DefWindowProcW, GWLP_WNDPROC, GetWindowLongPtrW, GetWindowThreadProcessId,
    HTCAPTION, HTCLIENT, HTMAXBUTTON, IsZoomed, NCCALCSIZE_PARAMS, SW_MAXIMIZE, SW_RESTORE,
    SetWindowLongPtrW, ShowWindow, TITLEBARINFOEX, WM_GETDPISCALEDSIZE, WM_GETTITLEBARINFOEX,
    WM_MOUSEMOVE, WM_NCCALCSIZE, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN,
    WM_NCLBUTTONUP, WM_NCMBUTTONDBLCLK, WM_NCMBUTTONDOWN, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE,
    WM_NCRBUTTONDBLCLK, WM_NCRBUTTONDOWN, WM_NCRBUTTONUP, WM_NCXBUTTONDBLCLK, WM_NCXBUTTONDOWN,
    WNDPROC,
};

use camcraft_ui_kit::window_chrome::caption;

use super::helpers::{
    border_hit, caption_code, client_point, framed_size, leave_auto_hide_taskbar_reachable,
    report_press, report_title_bar, resizable, screen_point, side_frame, snapped, watch_for_leave,
};

static PREVIOUS: Mutex<Vec<(u64, isize)>> = Mutex::new(Vec::new());

fn replaced() -> MutexGuard<'static, Vec<(u64, isize)>> {
    PREVIOUS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn install(window: &winit::window::Window) -> bool {
    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(window) = handle.as_raw() else {
        return false;
    };
    attach(window.hwnd.get() as HWND)
}

pub(super) fn uninstall(window: &winit::window::Window) {
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(window) = handle.as_raw() else {
        return;
    };
    let hwnd = window.hwnd.get() as HWND;
    let id = window_id(hwnd);
    let previous = previous_address(hwnd);
    if previous != 0 {
        // SAFETY: the recorded address is the procedure that this window used
        // before `attach`.
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, previous);
        }
    }
    replaced().retain(|(known, _)| *known != id);
    caption::closed(id);
}

pub(super) fn window_id(hwnd: HWND) -> u64 {
    hwnd as usize as u64
}

fn attach(hwnd: HWND) -> bool {
    let ours = caption_proc as *const () as isize;
    let (thread, current) = unsafe {
        (
            GetWindowThreadProcessId(hwnd, std::ptr::null_mut()),
            GetWindowLongPtrW(hwnd, GWLP_WNDPROC),
        )
    };
    if current == 0 || thread == 0 || thread != unsafe { GetCurrentThreadId() } {
        return false;
    }
    let id = window_id(hwnd);
    if current != ours {
        {
            let mut entries = replaced();
            entries.retain(|(known, _)| *known != id);
            entries.push((id, current));
        }
        // SAFETY: `hwnd` is a live window owned by this thread.
        let previous = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, ours) };
        let mut entries = replaced();
        if previous == 0 {
            entries.retain(|(known, _)| *known != id);
            return false;
        }
        if let Some(entry) = entries.iter_mut().find(|(known, _)| *known == id) {
            entry.1 = previous;
        }
    }
    caption::hooked(id);
    true
}

fn previous_address(hwnd: HWND) -> isize {
    let id = window_id(hwnd);
    replaced()
        .iter()
        .find(|(known, _)| *known == id)
        .map_or(0, |(_, address)| *address)
}

fn previous(hwnd: HWND) -> WNDPROC {
    let address = previous_address(hwnd);
    // SAFETY: the stored nonzero value is the WNDPROC that was replaced.
    (address != 0).then(|| unsafe {
        std::mem::transmute::<isize, unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>(
            address,
        )
    })
}

unsafe extern "system" fn caption_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let previous = previous(hwnd);
    let call_previous = || unsafe {
        if previous.is_some() {
            CallWindowProcW(previous, hwnd, message, wparam, lparam)
        } else {
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
    };
    let id = window_id(hwnd);
    match message {
        WM_NCHITTEST => {
            let default = call_previous();
            let (x, y) = screen_point(lparam);
            if let Some(border) = border_hit(hwnd, x, y) {
                return border as LRESULT;
            }
            if default != HTCLIENT as LRESULT {
                return default;
            }
            client_point(hwnd, x, y)
                .and_then(|(x, y)| caption_code(caption::hit(id, x, y)))
                .map_or(default, |code| code as LRESULT)
        }
        WM_NCMOUSEMOVE => {
            let result = call_previous();
            let (x, y) = screen_point(lparam);
            caption::pointer(id, client_point(hwnd, x, y));
            watch_for_leave(hwnd);
            if wparam != HTMAXBUTTON as WPARAM {
                caption::set_maximize_pressed(id, false);
            }
            result
        }
        WM_MOUSEMOVE | WM_NCMOUSELEAVE => {
            caption::pointer(id, None);
            caption::set_maximize_pressed(id, false);
            call_previous()
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wparam == HTMAXBUTTON as WPARAM => {
            report_press(hwnd, lparam);
            caption::set_maximize_pressed(id, true);
            0
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK | WM_NCMBUTTONDOWN | WM_NCMBUTTONDBLCLK
        | WM_NCXBUTTONDOWN | WM_NCXBUTTONDBLCLK => {
            if wparam == HTCAPTION as WPARAM {
                report_press(hwnd, lparam);
            }
            call_previous()
        }
        WM_NCLBUTTONUP if wparam == HTMAXBUTTON as WPARAM => {
            if caption::set_maximize_pressed(id, false) {
                // SAFETY: `hwnd` is the live window that delivered this message.
                unsafe {
                    ShowWindow(
                        hwnd,
                        if IsZoomed(hwnd) != 0 {
                            SW_RESTORE
                        } else {
                            SW_MAXIMIZE
                        },
                    );
                }
            }
            0
        }
        WM_NCRBUTTONDOWN | WM_NCRBUTTONDBLCLK if wparam == HTCAPTION as WPARAM => 0,
        WM_NCRBUTTONUP if wparam == HTCAPTION as WPARAM => {
            let (x, y) = screen_point(lparam);
            if let Some((x, y)) = client_point(hwnd, x, y) {
                caption::secondary_click(id, x, y);
            }
            0
        }
        WM_GETTITLEBARINFOEX => {
            let result = call_previous();
            if let Some(info) = unsafe { (lparam as *mut TITLEBARINFOEX).as_mut() } {
                report_title_bar(hwnd, info);
            }
            result
        }
        WM_GETDPISCALEDSIZE => {
            let dpi = wparam as u32;
            match (
                resizable(hwnd) && !snapped(hwnd),
                super::helpers::client_size(hwnd),
                unsafe { (lparam as *mut SIZE).as_mut() },
            ) {
                (true, Some(size), Some(output)) => {
                    let old_dpi = unsafe { GetDpiForWindow(hwnd) };
                    match framed_size(
                        camcraft_ui_kit::window_chrome::dpi_scaled_size(size, old_dpi, dpi),
                        side_frame(hwnd, dpi),
                    ) {
                        Some(size) => {
                            *output = size;
                            1
                        }
                        None => call_previous(),
                    }
                }
                _ => call_previous(),
            }
        }
        WM_NCCALCSIZE => {
            let result = call_previous();
            if wparam != 0
                && let Some(params) = unsafe { (lparam as *mut NCCALCSIZE_PARAMS).as_mut() }
            {
                leave_auto_hide_taskbar_reachable(hwnd, &mut params.rgrc[0]);
            }
            result
        }
        WM_NCDESTROY => {
            caption::closed(id);
            let address = previous_address(hwnd);
            replaced().retain(|(known, _)| *known != id);
            if address != 0 {
                // SAFETY: restore the procedure we replaced before returning to
                // it for the final message.
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_WNDPROC, address);
                }
            }
            call_previous()
        }
        _ => call_previous(),
    }
}
