//! Platform gate for the custom native application frame.
//!
//! Provenance: adapted with recorded permission from SolidCraft
//! `apps/solidcraft/src/native_frame.rs` at
//! `f6c96216790db2919f160f531981975550bf5c6c`, under Apache-2.0
//! (SolidCraft is MIT OR Apache-2.0). CamCraft keeps one main-window frame and
//! omits SolidCraft's class icon, pop-out registry, smooth-drag preference, and
//! off-screen recovery.

#[cfg(target_os = "windows")]
use egui_wgpu::wgpu;
use winit::window::{Window, WindowAttributes};

use crate::egui_app::gpu::GpuPick;

#[cfg(target_os = "windows")]
mod frame;
#[cfg(target_os = "windows")]
mod helpers;
#[cfg(target_os = "windows")]
mod hit;

pub(super) fn prepare(attributes: WindowAttributes, pick: GpuPick) -> (WindowAttributes, bool) {
    #[cfg(target_os = "windows")]
    {
        let custom = !matches!(pick, GpuPick::Prefer(wgpu::Backend::Gl));
        let attributes = if custom {
            use winit::platform::windows::WindowAttributesExtWindows as _;
            attributes
                .with_decorations(false)
                .with_undecorated_shadow(true)
        } else {
            attributes
        };
        (attributes, custom)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = pick;
        (attributes, false)
    }
}

pub(super) fn install(window: &Window) -> bool {
    #[cfg(target_os = "windows")]
    {
        frame::install(window)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window;
        false
    }
}

pub(super) fn fallback_for_gl(window: &Window, custom: bool, gl: bool) -> bool {
    if !(custom && gl) {
        return custom;
    }
    #[cfg(target_os = "windows")]
    {
        frame::uninstall(window);
        window.set_decorations(true);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = window;
    false
}

#[cfg(test)]
mod tests;
