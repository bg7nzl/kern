//! P1 v2 Block 1 (`PAGE_GRID`): Clean Animated 3x2 Thumbnail Grid (Zero Status Bar Overlap).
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
        api.draw_text(64, 24, b"No images yet", FONT_MUMATRIX, COLOR_FILL, ALIGN_CENTER);
        api.draw_text(
            64,
            35,
            b"Bind Screenshot in",
            FONT_TOMTHUMB,
            COLOR_FILL,
            ALIGN_CENTER,
        );
        api.draw_text(
            64,
            43,
            b"Settings > Buttons",
            FONT_TOMTHUMB,
            COLOR_FILL,
            ALIGN_CENTER,
        );
        dither_rect(api, 0, 53, 128, 1, 8);
        api.draw_key_badge(3, 55, b"*", b"Refresh");
        draw_key_badge_right(api, 125, 55, b"E", b"Back");
        return;
    }

    // 1. Draw smoothly animated 2px solid selection frame behind the active tile
    let sx = if st.sel_x > 0 { st.sel_x } else { 4 };
    let sy = (if st.sel_y > 0 { st.sel_y } else { 10 }) - st.cur_y;
    if sy >= 8 && sy + 18 <= 53 {
        api.fill_rect(sx - 2, sy - 2, 40, 22, COLOR_FILL);
        api.fill_rect(sx + 1, sy + 1, 34, 16, COLOR_CLEAR);
    }

    // 2. Scrollable 3-column thumbnail grid strictly inside viewport y = 10..52 (zero overlap!)
    let mut i = 0u8;
    while i < st.count {
        let col = (i % 3) as i16;
        let row = (i / 3) as i16;
        let tx = 4 + col * 40;
        let ty = 10 + row * 21 - st.cur_y;
        if ty >= 9 && ty + 18 <= 52 {
            if i != st.sel {
                // Subtle dithered border on unselected tiles for refined visual hierarchy
                api.draw_rect(tx, ty, 36, 18, COLOR_FILL);
            }
            let ready = unsafe { *st.thumb_ready.get_unchecked(i as usize) };
            if ready == 1 {
                let bmp = unsafe { st.thumbs.get_unchecked(i as usize) };
                api.draw_bitmap(tx + 2, ty + 1, THUMB_W as u8, THUMB_H as u8, bmp);
            } else {
                let tag: &[u8] = if ready == 2 { b"!" } else { b"..." };
                api.draw_text(tx + 18, ty + 11, tag, FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
            }
        }
        i += 1;
    }

    // Clean top mask above y=8 so scrolled tiles never touch the status bar
    api.fill_rect(0, 0, 128, 8, COLOR_CLEAR);

    // Thin right-edge scrollbar when > 6 images
    if st.count > 6 {
        let total_rows = ((st.count + 2) / 3) as i16;
        let max_scroll = (total_rows * 21 - 42).max(1);
        let track_h = 40i16;
        let thumb_h = ((track_h * 2) / total_rows).clamp(8, track_h);
        let thumb_y = 10 + ((st.cur_y as i32 * (track_h - thumb_h) as i32) / max_scroll as i32) as i16;
        api.fill_rect(126, thumb_y, 2, thumb_h as u8, COLOR_FILL);
    }

    // Crisp bottom footer bar with 50% dithered top divider & native rounded key badge
    api.fill_rect(0, 53, 128, 11, COLOR_CLEAR);
    dither_rect(api, 0, 53, 128, 1, 8);
    let sel_name = unsafe { st.names.get_unchecked(st.sel as usize) };
    let nlen = cstr_len(sel_name).min(15);
    api.draw_text(3, 61, subslice(sel_name, 0, nlen), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    let lbl: &[u8] = if st.pick_mode != 0 { b"Pick" } else { b"View" };
    let bw = api.measure_text(lbl, FONT_TOMTHUMB) + 12;
    api.draw_key_badge(125 - bw, 55, b"M", lbl);
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut GalleryState) };
    if cmd == 250 {
        let n = api.ipc_handoff_take(HANDOFF_GALLERY_PATH, &mut st.path_buf);
        if n >= 5 {
            let fmt = detect_ext(subslice(&st.path_buf, 0, n));
            if fmt != 0xFF {
                st.from_intent = 1;
                st.intent_len = n as u8;
                st.intent_fmt = fmt;
                st.count = 1;
                return 1;
            }
        }
        return 0;
    }
    render_grid(api, st);
    1
}

krx_entry!(page_entry);
