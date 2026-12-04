use crate::config::{AnchorSide, RemainingMode};
use crate::state::PixelRect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutTarget {
    pub hwnd: isize,
    pub is_pinned: bool,
    pub rect: PixelRect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputedLayout {
    pub anchor_rect: Option<PixelRect>,
    pub remaining_rect: PixelRect,
    pub placements: Vec<LayoutTarget>,
}

/// Computes pixel coordinates for an optional pinned anchor and the remaining windows
/// within `work_area`, respecting `gap_px` outer and inner margins.
pub fn compute_layout(
    work_area: PixelRect,
    gap_px: i32,
    anchor: Option<(isize, AnchorSide, u8)>,
    remaining_mode: RemainingMode,
    remaining_hwnds: &[isize],
    foreground_hwnd: Option<isize>,
) -> ComputedLayout {
    let gap = gap_px.max(0);
    let inner = PixelRect {
        left: work_area.left + gap,
        top: work_area.top + gap,
        right: (work_area.right - gap).max(work_area.left + gap + 1),
        bottom: (work_area.bottom - gap).max(work_area.top + gap + 1),
    };

    let mut placements = Vec::new();
    let (anchor_rect, remaining_rect) = if let Some((pin_hwnd, side, size_percent)) = anchor {
        let pct = (size_percent.clamp(15, 70)) as i32;
        let available_w = (inner.width() - gap).max(200);
        let anchor_w = ((available_w * pct) / 100).max(160).min(available_w - 160);

        let (a_rect, r_rect) = match side {
            AnchorSide::Left => (
                PixelRect {
                    left: inner.left,
                    top: inner.top,
                    right: inner.left + anchor_w,
                    bottom: inner.bottom,
                },
                PixelRect {
                    left: inner.left + anchor_w + gap,
                    top: inner.top,
                    right: inner.right,
                    bottom: inner.bottom,
                },
            ),
            AnchorSide::Right => {
                let rem_w = available_w - anchor_w;
                (
                    PixelRect {
                        left: inner.left + rem_w + gap,
                        top: inner.top,
                        right: inner.right,
                        bottom: inner.bottom,
                    },
                    PixelRect {
                        left: inner.left,
                        top: inner.top,
                        right: inner.left + rem_w,
                        bottom: inner.bottom,
                    },
                )
            }
        };

        placements.push(LayoutTarget {
            hwnd: pin_hwnd,
            is_pinned: true,
            rect: a_rect,
        });
        (Some(a_rect), r_rect)
    } else {
        (None, inner)
    };

    if remaining_hwnds.is_empty() {
        return ComputedLayout {
            anchor_rect,
            remaining_rect,
            placements,
        };
    }

    match remaining_mode {
        RemainingMode::Focus => {
            let target_hwnd = foreground_hwnd
                .filter(|fg| remaining_hwnds.contains(fg))
                .unwrap_or(remaining_hwnds[0]);
            placements.push(LayoutTarget {
                hwnd: target_hwnd,
                is_pinned: false,
                rect: remaining_rect,
            });
        }
        RemainingMode::Split => {
            let rects = split_rect(remaining_rect, remaining_hwnds.len(), gap);
            for (&hwnd, rect) in remaining_hwnds.iter().zip(rects.into_iter()) {
                placements.push(LayoutTarget {
                    hwnd,
                    is_pinned: false,
                    rect,
                });
            }
        }
    }

    ComputedLayout {
        anchor_rect,
        remaining_rect,
        placements,
    }
}

/// Divides `area` into `count` slots: vertical stack for 1..=3 windows, 2-column grid for 4+.
pub fn split_rect(area: PixelRect, count: usize, gap: i32) -> Vec<PixelRect> {
    if count == 0 {
        return Vec::new();
    }
    if count == 1 {
        return vec![area];
    }

    let gap = gap.max(0);
    if count <= 3 {
        let total_gaps = gap * (count as i32 - 1);
        let row_h = ((area.height() - total_gaps).max(count as i32 * 80)) / count as i32;
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let top = area.top + (i as i32) * (row_h + gap);
            let bottom = if i + 1 == count {
                area.bottom
            } else {
                top + row_h
            };
            out.push(PixelRect {
                left: area.left,
                top,
                right: area.right,
                bottom,
            });
        }
        return out;
    }

    let cols = 2usize;
    let rows = count.div_ceil(cols);
    let col_w = ((area.width() - gap).max(160)) / 2;
    let total_row_gaps = gap * (rows as i32 - 1);
    let row_h = ((area.height() - total_row_gaps).max(rows as i32 * 80)) / rows as i32;

    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let r = idx / cols;
        let c = idx % cols;
        let is_last_odd = idx + 1 == count && count % 2 == 1;

        let left = area.left + (c as i32) * (col_w + gap);
        let right = if is_last_odd || c + 1 == cols {
            area.right
        } else {
            left + col_w
        };
        let top = area.top + (r as i32) * (row_h + gap);
        let bottom = if r + 1 == rows {
            area.bottom
        } else {
            top + row_h
        };

        out.push(PixelRect {
            left,
            top,
            right,
            bottom,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: PixelRect = PixelRect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1032,
    };

    #[test]
    fn focus_mode_with_left_anchor() {
        let layout = compute_layout(
            MONITOR,
            6,
            Some((101, AnchorSide::Left, 30)),
            RemainingMode::Focus,
            &[201, 202],
            Some(202),
        );
        let anchor = layout.anchor_rect.expect("anchor rect");
        assert_eq!(anchor.left, 6);
        assert_eq!(anchor.top, 6);
        assert_eq!(anchor.bottom, 1026);
        assert_eq!(layout.remaining_rect.left, anchor.right + 6);
        assert_eq!(layout.remaining_rect.right, 1914);
        assert_eq!(layout.placements.len(), 2);
        assert_eq!(layout.placements[1].hwnd, 202);
        assert_eq!(layout.placements[1].rect, layout.remaining_rect);
    }

    #[test]
    fn split_mode_without_anchor_expands_full_width() {
        let layout = compute_layout(
            MONITOR,
            6,
            None,
            RemainingMode::Split,
            &[201, 202, 203],
            None,
        );
        assert!(layout.anchor_rect.is_none());
        assert_eq!(layout.remaining_rect.left, 6);
        assert_eq!(layout.remaining_rect.right, 1914);
        assert_eq!(layout.placements.len(), 3);
        assert_eq!(layout.placements[0].rect.top, 6);
        assert_eq!(layout.placements[2].rect.bottom, 1026);
    }

    #[test]
    fn right_anchor_places_remaining_first() {
        let layout = compute_layout(
            MONITOR,
            8,
            Some((101, AnchorSide::Right, 25)),
            RemainingMode::Focus,
            &[201],
            Some(201),
        );
        let anchor = layout.anchor_rect.expect("anchor");
        assert!(layout.remaining_rect.right < anchor.left);
        assert_eq!(anchor.left - layout.remaining_rect.right, 8);
    }
}
