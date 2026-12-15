//! Pure Win32 title-bar hit and size arithmetic.
//!
//! Provenance: adapted with recorded permission from SolidCraft
//! `apps/solidcraft/src/native_frame.rs` at
//! `f6c96216790db2919f160f531981975550bf5c6c`, under Apache-2.0.

use egui::{Pos2, Rect, ResizeDirection, Vec2, pos2, vec2};

pub(super) fn resize_border_px(scale: f32) -> f32 {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    (8.0 * scale).round().max(1.0)
}

pub(super) fn resize_hit(window: Rect, point: Pos2, edge: f32) -> Option<ResizeDirection> {
    use ResizeDirection::*;
    if !(window.is_positive()
        && edge > 0.0
        && point.x >= window.left()
        && point.x < window.right()
        && point.y >= window.top()
        && point.y < window.bottom())
    {
        return None;
    }
    let corner = edge * 2.0;
    [
        (zone(window.left_top(), vec2(window.width(), edge)), North),
        (
            zone(
                pos2(window.left(), window.bottom() - edge),
                vec2(window.width(), edge),
            ),
            South,
        ),
        (zone(window.left_top(), vec2(edge, window.height())), West),
        (
            zone(
                pos2(window.right() - edge, window.top()),
                vec2(edge, window.height()),
            ),
            East,
        ),
        (zone(window.left_top(), Vec2::splat(corner)), NorthWest),
        (
            zone(window.right_top() - vec2(corner, 0.0), Vec2::splat(corner)),
            NorthEast,
        ),
        (
            zone(
                window.left_bottom() - vec2(0.0, corner),
                Vec2::splat(corner),
            ),
            SouthWest,
        ),
        (
            zone(
                window.right_bottom() - Vec2::splat(corner),
                Vec2::splat(corner),
            ),
            SouthEast,
        ),
    ]
    .into_iter()
    .rev()
    .find(|(rect, _)| rect.contains(point))
    .map(|(_, direction)| direction)
}

fn zone(at: Pos2, size: Vec2) -> Rect {
    Rect::from_min_size(at, size)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct AutoHideEdges {
    pub left: bool,
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
}

pub(super) fn shrink_for_auto_hide(
    rect: (i32, i32, i32, i32),
    edges: AutoHideEdges,
) -> (i32, i32, i32, i32) {
    let (left, top, right, bottom) = rect;
    let next = (
        left + i32::from(edges.left),
        top + i32::from(edges.top),
        right - i32::from(edges.right),
        bottom - i32::from(edges.bottom),
    );
    if next.2 > next.0 && next.3 > next.1 {
        next
    } else {
        rect
    }
}
