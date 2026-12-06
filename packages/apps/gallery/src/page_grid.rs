//! P1 v2 Block 1 (`PAGE_GRID`): Animated 3x2 Downscaled Thumbnail Grid Renderer.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable,
    krx_entry,
};
use shared::*;

fn render_grid(api: &KrxApiTable, st: &mut GalleryState) {
    if st.count == 0 {
        api.draw_text(64, 28, b"No images yet", FONT_MUMATRIX, COLOR_FILL, ALIGN_CENTER);
        api.draw_text(
            64,
            39,
            b"Press * to snap screen",
            FONT_TOMTHUMB,
            COLOR_FILL,
            ALIGN_CENTER,
        );
        draw_key_badge(api, 2, 56, b"*", b"Snap");
        draw_key_badge_right(api, 126, 56, b"Hold EXIT", b"Close");
        return;
    }

    // Scrollable 3-column thumbnail grid (viewport y = 9..54)
    let mut i = 0u8;
    while i < st.count {
        let col = (i % 3) as i16;
        let row = (i / 3) as i16;
        let tx = 4 + col * 40;
        let ty = 10 + row * 22 - st.cur_y;
        if ty + 20 >= 8 && ty <= 54 {
            let is_sel = i == st.sel;
            if is_sel {
                api.fill_rect(tx - 1, ty - 1, 38, 20, COLOR_FILL);
                api.fill_rect(tx + 1, ty + 1, 34, 16, COLOR_CLEAR);
            } else {
                api.draw_rect(tx, ty, 36, 18, COLOR_FILL);
            }
            if unsafe { *st.thumb_ready.get_unchecked(i as usize) } != 0 {
                let bmp = unsafe { st.thumbs.get_unchecked(i as usize) };
                api.draw_bitmap(tx + 2, ty + 1, THUMB_W as u8, THUMB_H as u8, bmp);
            } else {
                api.draw_text(tx + 18, ty + 11, b"...", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
            }
        }
        i += 1;
    }

    // Thin right-edge scrollbar when > 6 images
    if st.count > 6 {
        let total_rows = ((st.count + 2) / 3) as i16;
        let max_scroll = (total_rows * 22 - 44).max(1);
        let track_h = 42i16;
        let thumb_h = ((track_h * 2) / total_rows).clamp(8, track_h);
        let thumb_y = 10 + ((st.cur_y as i32 * (track_h - thumb_h) as i32) / max_scroll as i32) as i16;
        api.fill_rect(126, thumb_y, 2, thumb_h as u8, COLOR_FILL);
    }

    // Clear footer bar and draw selected filename + keybind badges
    api.fill_rect(0, 54, 128, 10, COLOR_CLEAR);
    api.draw_line(0, 54, 127, 54, COLOR_FILL);
    let sel_name = unsafe { st.names.get_unchecked(st.sel as usize) };
    let nlen = cstr_len(sel_name).min(13);
    api.draw_text(2, 62, subslice(sel_name, 0, nlen), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    draw_key_badge(api, 66, 56, b"*", b"Snap");
    draw_key_badge_right(api, 126, 56, b"M", b"View");
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut GalleryState) };
    render_grid(api, st);
    1
}

krx_entry!(page_entry);
