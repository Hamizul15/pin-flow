/// Generates a crisp 32x32 RGBA icon representing PinFlow's asymmetric split layout
/// (amber-orange pinned column on the left, slate workspace pane on the right).
pub fn generate_rgba_icon(paused: bool) -> (Vec<u8>, u32, u32) {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];

    let bg = [24u8, 28, 36, 255];
    let border = [64u8, 72, 88, 255];
    let anchor = if paused {
        [148u8, 163, 184, 255]
    } else {
        [56u8, 165, 245, 255]
    };
    let workspace = if paused {
        [100u8, 116, 139, 255]
    } else {
        [226u8, 232, 240, 255]
    };

    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let in_box = (2..30).contains(&x) && (2..30).contains(&y);
            if !in_box {
                continue;
            }
            let is_corner = (x == 2 || x == 29) && (y == 2 || y == 29);
            if is_corner {
                continue;
            }

            let is_border = x == 2 || x == 29 || y == 2 || y == 29;
            let color = if is_border {
                border
            } else if (5..=12).contains(&x) && (5..=26).contains(&y) {
                anchor
            } else if (15..=26).contains(&x) && (5..=26).contains(&y) {
                workspace
            } else {
                bg
            };

            rgba[idx..idx + 4].copy_from_slice(&color);
        }
    }

    (rgba, size as u32, size as u32)
}
