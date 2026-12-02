//! Advanced graphical primitives (Bresenham lines, circles, rounded rects, dotted lines).

use crate::{Canvas, Color};

/// Draw line using 4x/8x page-word fast paths for axis-aligned lines and Bresenham for diagonals.
pub fn draw_line(canvas: &mut Canvas, mut x0: i16, mut y0: i16, x1: i16, y1: i16, color: Color) {
    if y0 == y1 {
        let (sx, ex) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        canvas.fill_rect_i(sx, y0, ex - sx + 1, 1, color);
        return;
    }
    if x0 == x1 {
        let (sy, ey) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        canvas.fill_rect_i(x0, sy, 1, ey - sy + 1, color);
        return;
    }
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;

    loop {
        canvas.draw_pixel_i(x0, y0, color);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

// Circle & rounded rect primitives removed to save 1.3KB flash

/// Draw horizontal dotted line for grid or graph dividers.
/// Hoists page/bit mask and marks the dirty span once instead of per-dot `draw_pixel`.
pub fn draw_dotted_line_h(canvas: &mut Canvas, x0: i16, x1: i16, y: i16, step: u8, color: Color) {
    if y < 0 || y >= canvas.height() as i16 {
        return;
    }
    let start = x0.min(x1).max(0) as usize;
    let end = x0.max(x1).min(canvas.width() as i16 - 1);
    if end < start as i16 {
        return;
    }
    let end = end as usize;
    let step = step.max(1) as usize;

    #[cfg(not(feature = "grayscale"))]
    if matches!(color, Color::Fill | Color::Clear | Color::Invert) {
        let page = (y as usize) >> 3;
        let mask = 1u8 << (y & 7);
        let (and_m, xor_m) = match color {
            Color::Fill => (!mask, mask),
            Color::Clear => (!mask, 0),
            _ => (0xFF, mask),
        };
        let row = unsafe { canvas.buffer.get_unchecked_mut(page) };
        let mut x = start;
        while x <= end {
            let cell = unsafe { row.get_unchecked_mut(x) };
            *cell = (*cell & and_m) ^ xor_m;
            x += step;
        }
        canvas.mark_span(page, start as u8, end as u8);
        return;
    }

    let mut x = start;
    while x <= end {
        canvas.draw_pixel(x as u8, y as u8, color);
        x += step;
    }
}

/// Draw 1-bit monochrome bitmap.
pub fn draw_bitmap(
    canvas: &mut Canvas,
    x: i16,
    y: i16,
    width: u8,
    height: u8,
    data: &[u8],
    color: Color,
) {
    let bytes_per_row = (width as usize + 7) >> 3;
    if data.len() < (height as usize).saturating_mul(bytes_per_row) {
        return;
    }
    crate::media::draw_bitmap_clipped(canvas, x, y, width, height, data, 0, 128, color);
}

/// Decompress a 128x64 PackBits RLE page-packed bitmap into `canvas`.
pub fn draw_rle_splash(canvas: &mut Canvas, rle: &[u8]) {
    canvas.clear();
    utils::codec::packbits_decompress_clamped(rle, canvas.buffer_flat_mut());
    canvas.sync_planes();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_bitmap_ignores_truncated_buffer() {
        let mut canvas = Canvas::new();
        draw_bitmap(&mut canvas, 0, 0, 16, 4, &[0xFF, 0xFF], Color::Fill);
        assert_eq!(canvas.buffer[0][0], 0);
    }

    #[test]
    fn draw_line_axis_aligned_and_dotted_match_pixel_oracle() {
        let mut got = Canvas::new();
        let mut want = Canvas::new();

        // Horizontal (forward & reversed, clipped)
        draw_line(&mut got, -4, 5, 20, 5, Color::Fill);
        draw_line(&mut got, 60, 12, 10, 12, Color::Fill);
        for x in 0..=20 {
            want.draw_pixel(x, 5, Color::Fill);
        }
        for x in 10..=60 {
            want.draw_pixel(x, 12, Color::Fill);
        }

        // Vertical (forward & reversed, spanning multiple pages)
        draw_line(&mut got, 7, 3, 7, 30, Color::Fill);
        draw_line(&mut got, 40, 50, 40, 10, Color::Invert);
        for y in 3..=30 {
            want.draw_pixel(7, y, Color::Fill);
        }
        for y in 10..=50 {
            want.draw_pixel(40, y, Color::Invert);
        }

        // Dotted horizontal line
        draw_dotted_line_h(&mut got, 100, 4, 25, 3, Color::Fill);
        let mut x = 4u8;
        while x <= 100 {
            want.draw_pixel(x, 25, Color::Fill);
            x += 3;
        }

        assert_eq!(got.buffer, want.buffer);
    }
}
