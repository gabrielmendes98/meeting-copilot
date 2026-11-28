//! Overlay placement (`src/overlay-layout.ts`).

use crate::types::Rect;

/// Keep the complete panel reachable, including displays with negative origins
/// (`constrainOverlay`). The panel shrinks to the work area, then its origin is
/// clamped so the whole panel lies inside it.
pub fn constrain_overlay(bounds: Rect, work_area: Rect) -> Rect {
    let width = bounds.width.min(work_area.width);
    let height = bounds.height.min(work_area.height);
    let clamp = |value: i32, start: i32, span: i32, size: i32| -> i32 {
        let max = i64::from(start) + i64::from(span) - i64::from(size);
        i64::from(value).max(i64::from(start)).min(max) as i32
    };
    Rect {
        x: clamp(bounds.x, work_area.x, work_area.width, width),
        y: clamp(bounds.y, work_area.y, work_area.height, height),
        width,
        height,
    }
}
