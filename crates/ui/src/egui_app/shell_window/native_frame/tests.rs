#[cfg(target_os = "windows")]
mod windows {
    use super::super::{helpers, hit, prepare};
    use egui_wgpu::wgpu;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT, SIZE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTMAXBUTTON, HTTOP, HTTOPLEFT, HTTOPRIGHT,
    };
    use winit::window::WindowAttributes;

    use crate::egui_app::gpu::GpuPick;

    #[test]
    fn explicit_gl_keeps_the_system_title_bar() {
        let (_, custom) = prepare(
            WindowAttributes::default(),
            GpuPick::Prefer(wgpu::Backend::Gl),
        );
        assert!(!custom);
    }

    #[test]
    fn automatic_windows_start_requests_the_custom_frame() {
        let (attributes, custom) = prepare(WindowAttributes::default(), GpuPick::Auto);
        assert!(custom);
        assert!(!attributes.decorations);
    }

    #[test]
    fn the_resize_border_is_scaled_and_never_zero() {
        for (scale, expected) in [(1.0, 8.0), (1.25, 10.0), (1.5, 12.0), (2.0, 16.0)] {
            assert_eq!(hit::resize_border_px(scale), expected);
        }
        for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(hit::resize_border_px(bad), 8.0);
        }
    }

    #[test]
    fn caption_and_maximize_hits_have_windows_codes() {
        assert_eq!(
            helpers::caption_code(camcraft_ui_kit::window_chrome::caption::CaptionHit::Drag),
            Some(HTCAPTION)
        );
        assert_eq!(
            helpers::caption_code(
                camcraft_ui_kit::window_chrome::caption::CaptionHit::MaximizeButton
            ),
            Some(HTMAXBUTTON)
        );
    }

    #[test]
    fn top_edges_and_corners_have_resize_hits() {
        let rect = RECT {
            left: 100,
            top: 50,
            right: 1100,
            bottom: 750,
        };
        assert_eq!(helpers::border_hit_code(rect, 600, 53, 8.0), Some(HTTOP));
        assert_eq!(
            helpers::border_hit_code(rect, 100, 50, 8.0),
            Some(HTTOPLEFT)
        );
        assert_eq!(
            helpers::border_hit_code(rect, 1099, 50, 8.0),
            Some(HTTOPRIGHT)
        );
        assert_eq!(
            helpers::border_hit_code(rect, 100, 749, 8.0),
            Some(HTBOTTOMLEFT)
        );
        assert_eq!(
            helpers::border_hit_code(rect, 1099, 749, 8.0),
            Some(HTBOTTOMRIGHT)
        );
    }

    #[test]
    fn dpi_frame_size_keeps_the_logical_client_size() {
        assert_eq!(
            helpers::framed_size(Some((1500, 1000)), Some((8, 8, 8)))
                .map(|size: SIZE| (size.cx, size.cy)),
            Some((1516, 1008))
        );
    }

    #[test]
    fn signed_screen_coordinates_are_preserved() {
        let message = |x: i16, y: i16| ((y as u16 as u32) << 16 | x as u16 as u32) as LPARAM;
        assert_eq!(helpers::screen_point(message(-1280, -40)), (-1280, -40));
    }

    #[test]
    fn maximized_rect_leaves_one_pixel_at_auto_hide_edges() {
        let rect = (0, 0, 1920, 1080);
        let edges = hit::AutoHideEdges {
            left: true,
            top: true,
            right: true,
            bottom: true,
        };
        assert_eq!(hit::shrink_for_auto_hide(rect, edges), (1, 1, 1919, 1079));
        let _ = HWND::default();
    }
}
