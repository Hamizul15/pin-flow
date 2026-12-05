/// Generates a crisp anti-aliased RGBA icon matching PinFlow's blue brand mark
/// (rounded `#0067C0` tile with white pinned left pane and soft right workspace pane).
pub fn generate_rgba_icon(paused: bool) -> (Vec<u8>, u32, u32) {
    let size = 32usize;
    (render_brand_icon_rgba(size, paused), size as u32, size as u32)
}

/// Renders the PinFlow brand icon at `size x size` pixels in straight RGBA order.
pub fn render_brand_icon_rgba(size: usize, paused: bool) -> Vec<u8> {
    let mut rgba = vec![0u8; size * size * 4];
    let s = size as f32;

    let bg = if paused {
        [96.0_f32, 106.0, 120.0]
    } else {
        [0.0_f32, 103.0, 192.0]
    };
    let anchor = if paused {
        [232.0_f32, 236.0, 240.0]
    } else {
        [255.0_f32, 255.0, 255.0]
    };
    let workspace = if paused {
        [176.0_f32, 186.0, 198.0]
    } else {
        [170.0_f32, 211.0, 244.0]
    };

    // Normalized geometry matching `paint_brand_mark` in `src/ui/app.rs`.
    let pad = 0.0625;
    let outer_r = 0.18;
    let inner_pad = 0.20;
    let inner_r = 0.07;
    let anchor_max_x = 0.44;
    let work_min_x = 0.50;

    for y in 0..size {
        for x in 0..size {
            let nx = (x as f32 + 0.5) / s;
            let ny = (y as f32 + 0.5) / s;

            let bg_cov = rounded_rect_coverage(nx, ny, pad, pad, 1.0 - pad, 1.0 - pad, outer_r, s);
            if bg_cov <= 0.0 {
                continue;
            }

            let a_cov = rounded_rect_coverage(
                nx,
                ny,
                inner_pad,
                inner_pad,
                anchor_max_x,
                1.0 - inner_pad,
                inner_r,
                s,
            );
            let w_cov = rounded_rect_coverage(
                nx,
                ny,
                work_min_x,
                inner_pad,
                1.0 - inner_pad,
                1.0 - inner_pad,
                inner_r,
                s,
            );

            let mut rgb = bg;
            if a_cov > 0.0 {
                rgb = lerp_rgb(rgb, anchor, a_cov);
            }
            if w_cov > 0.0 {
                rgb = lerp_rgb(rgb, workspace, w_cov);
            }

            let idx = (y * size + x) * 4;
            rgba[idx] = rgb[0].round().clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = rgb[1].round().clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = rgb[2].round().clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = (bg_cov * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    rgba
}

/// Encodes a multi-resolution Windows `.ico` containing 32-bit BGRA DIB images.
pub fn encode_brand_ico(sizes: &[usize]) -> Vec<u8> {
    let count = sizes.len();
    let header_size = 6 + count * 16;
    let mut entries = Vec::with_capacity(count);
    let mut blobs = Vec::with_capacity(count);
    let mut offset = header_size as u32;

    for &size in sizes {
        let rgba = render_brand_icon_rgba(size, false);
        let xor_bytes = size * size * 4;
        let and_stride = size.div_ceil(32) * 4;
        let and_bytes = and_stride * size;
        let res_bytes = (40 + xor_bytes + and_bytes) as u32;

        let mut blob = Vec::with_capacity(res_bytes as usize);
        // BITMAPINFOHEADER (40 bytes)
        blob.extend_from_slice(&40u32.to_le_bytes());
        blob.extend_from_slice(&(size as i32).to_le_bytes());
        blob.extend_from_slice(&((size * 2) as i32).to_le_bytes());
        blob.extend_from_slice(&1u16.to_le_bytes());
        blob.extend_from_slice(&32u16.to_le_bytes());
        blob.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        blob.extend_from_slice(&((xor_bytes + and_bytes) as u32).to_le_bytes());
        blob.extend_from_slice(&0i32.to_le_bytes());
        blob.extend_from_slice(&0i32.to_le_bytes());
        blob.extend_from_slice(&0u32.to_le_bytes());
        blob.extend_from_slice(&0u32.to_le_bytes());

        // XOR mask (bottom-up BGRA)
        for y in (0..size).rev() {
            for x in 0..size {
                let idx = (y * size + x) * 4;
                blob.push(rgba[idx + 2]);
                blob.push(rgba[idx + 1]);
                blob.push(rgba[idx]);
                blob.push(rgba[idx + 3]);
            }
        }

        // AND mask (bottom-up 1bpp, bit=1 where transparent)
        for y in (0..size).rev() {
            let mut row = vec![0u8; and_stride];
            for x in 0..size {
                let alpha = rgba[(y * size + x) * 4 + 3];
                if alpha == 0 {
                    row[x / 8] |= 0x80 >> (x % 8);
                }
            }
            blob.extend_from_slice(&row);
        }

        let dim = if size >= 256 { 0u8 } else { size as u8 };
        entries.push((dim, res_bytes, offset));
        offset += res_bytes;
        blobs.push(blob);
    }

    let mut ico = Vec::with_capacity(offset as usize);
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&(count as u16).to_le_bytes());

    for (dim, res_bytes, img_offset) in entries {
        ico.push(dim);
        ico.push(dim);
        ico.push(0);
        ico.push(0);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&res_bytes.to_le_bytes());
        ico.extend_from_slice(&img_offset.to_le_bytes());
    }

    for blob in blobs {
        ico.extend_from_slice(&blob);
    }

    ico
}

fn rounded_rect_coverage(
    x: f32,
    y: f32,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    radius: f32,
    scale: f32,
) -> f32 {
    let cx = (left + right) * 0.5;
    let cy = (top + bottom) * 0.5;
    let hw = (right - left) * 0.5 - radius;
    let hh = (bottom - top) * 0.5 - radius;
    let dx = (x - cx).abs() - hw;
    let dy = (y - cy).abs() - hh;
    let dist = dx.max(0.0).hypot(dy.max(0.0)) + dx.min(0.0).max(dy.min(0.0)) - radius;
    let px_dist = dist * scale;
    (0.5 - px_dist).clamp(0.0, 1.0)
}

fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_ico_contains_valid_directory_and_images() {
        let sizes = [16, 24, 32, 48, 64, 128];
        let ico = encode_brand_ico(&sizes);
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, sizes.len() as u8, 0]);
        assert_eq!(ico[6], 16);
        assert_eq!(ico[6 + 16], 24);
        assert_eq!(ico[6 + 32], 32);
        let (rgba, w, h) = generate_rgba_icon(false);
        assert_eq!((w, h), (32, 32));
        assert_eq!(rgba.len(), 32 * 32 * 4);
    }
}
