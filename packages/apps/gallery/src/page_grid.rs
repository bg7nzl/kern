//! P1 v2 Block 1 (`PAGE_GRID`): Smooth Pixel-Scrolled Grid/Large/List Views & Clean Footer.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable,
    krx_entry,
};
use shared::*;

#[inline(never)]
fn draw_thumb_cell(api: &KrxApiTable, st: &GalleryState, i: u8, bx: i16, by: i16, cx: i16, cy: i16) {
    let ready = unsafe { *st.thumb_ready.get_unchecked(i as usize) };
    if ready == 1 {
        let bmp = unsafe { st.thumbs.get_unchecked(i as usize) };
        api.draw_bitmap(bx, by, THUMB_W as u8, THUMB_H as u8, bmp);
    } else {
        let tag: &[u8] = if ready == 2 { b"!" } else { b"..." };
        api.draw_text(cx, cy, tag, FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
    }
}

/// Draw an intuitive corner dog-ear mark on a selected thumbnail (no tiny cramped checkboxes!).
#[inline(never)]
fn draw_mark_corner(api: &KrxApiTable, x: i16, y: i16) {
    api.fill_rect(x, y, 7, 7, COLOR_FILL);
    api.draw_line(x + 2, y + 3, x + 3, y + 4, COLOR_CLEAR);
    api.draw_line(x + 3, y + 4, x + 5, y + 2, COLOR_CLEAR);
}

fn render_grid(api: &KrxApiTable, st: &mut GalleryState) {
    if st.count == 0 {
        let msg: &[u8] = if st.scanned == 0 { b"Loading..." } else { b"No images yet" };
        api.draw_text(64, 27, msg, FONT_MUMATRIX, COLOR_FILL, ALIGN_CENTER);
        if st.scanned != 0 {
            api.draw_text(64, 39, b"Bind Screenshot in Buttons", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
        }
        draw_key_badge_right(api, 125, 55, b"E", b"Back");
        return;
    }

    let layout = st.layout_mode;
    let multi = st.sel_mask != 0;

    // 1. Gliding high-contrast selection frame
    let sx = st.sel_x;
    let sy = st.sel_y - st.cur_y;
    if layout == LAYOUT_LIST {
        if sy + 12 > 8 && sy < 53 {
            api.fill_rect(2, sy - 1, 120, 12, COLOR_FILL);
            api.clear_corners(2, sy - 1, 120, 12);
        }
    } else if layout == LAYOUT_LARGE {
        if sy + 35 > 8 && sy < 53 {
            api.fill_rect(sx - 2, sy - 2, 58, 39, COLOR_FILL);
            api.fill_rect(sx, sy, 54, 35, COLOR_CLEAR);
        }
    } else if sy + 18 > 8 && sy < 53 {
        api.fill_rect(sx - 2, sy - 2, 40, 22, COLOR_FILL);
        api.fill_rect(sx + 1, sy + 1, 34, 16, COLOR_CLEAR);
    }

    // 2. Render items with true pixel-level scrolling (masked cleanly at y=0..8 and y=53..64)
    let mut i = 0u8;
    while i < st.count {
        let ready = unsafe { *st.thumb_ready.get_unchecked(i as usize) };
        let checked = (st.sel_mask & (1u8 << (i & 7))) != 0;
        let is_sel = i == st.sel;
        if layout == LAYOUT_LIST {
            let ty = 10 + (i as i16) * 13 - st.cur_y;
            if ty + 12 > 8 && ty < 53 {
                let fg = if is_sel { COLOR_CLEAR } else { COLOR_FILL };
                let name = unsafe { st.names.get_unchecked(i as usize) };
                let nlen = cstr_len(name).min(18);
                let tx_lbl = if multi {
                    if checked {
                        api.fill_rect(5, ty + 2, 5, 5, fg);
                    } else {
                        api.draw_rect(5, ty + 2, 5, 5, fg);
                    }
                    13
                } else {
                    api.draw_rect(5, ty + 1, 8, 7, fg);
                    api.fill_rect(7, ty + 5, 4, 2, fg);
                    16
                };
                api.draw_text(tx_lbl, ty + 7, subslice(name, 0, nlen), FONT_TOMTHUMB, fg, ALIGN_LEFT);
            }
        } else if layout == LAYOUT_LARGE {
            let col = (i & 1) as i16;
            let row = (i >> 1) as i16;
            let tx = 5 + col * 60;
            let ty = 10 + row * 38 - st.cur_y;
            if ty + 35 > 8 && ty < 53 {
                if !is_sel {
                    api.draw_rect(tx, ty, 54, 35, COLOR_FILL);
                }
                draw_thumb_cell(api, st, i, tx + 11, ty + 4, tx + 27, ty + 15);
                let name = unsafe { st.names.get_unchecked(i as usize) };
                api.draw_text(
                    tx + 27,
                    ty + 31,
                    subslice(name, 0, cstr_len(name).min(12)),
                    FONT_TOMTHUMB,
                    COLOR_FILL,
                    ALIGN_CENTER,
                );
                if checked {
                    draw_mark_corner(api, tx + 46, ty + 1);
                }
            }
        } else {
            let (col, row): (i16, i16) = if i < 3 {
                (i as i16, 0)
            } else if i < 6 {
                ((i - 3) as i16, 1)
            } else {
                ((i - 6) as i16, 2)
            };
            let tx = 4 + col * 40;
            let ty = 10 + row * 21 - st.cur_y;
            if ty + 18 > 8 && ty < 53 {
                if !is_sel {
                    api.draw_rect(tx, ty, 36, 18, COLOR_FILL);
                }
                draw_thumb_cell(api, st, i, tx + 2, ty + 1, tx + 18, ty + 11);
                if checked {
                    draw_mark_corner(api, tx + 28, ty + 1);
                }
            }
        }
        i += 1;
    }

    // Clean top mask & proportional scrollbar (zero division!)
    api.fill_rect(0, 0, 128, 8, COLOR_CLEAR);
    let content_h: u16 = if layout == LAYOUT_LIST {
        (st.count as u16) * 13
    } else if layout == LAYOUT_LARGE {
        (((st.count as u16) + 1) >> 1) * 38
    } else if st.count <= 3 {
        21
    } else if st.count <= 6 {
        42
    } else {
        63
    };
    if content_h > 42 {
        api.draw_scrollbar(125, 9, 43, st.cur_y.max(0) as u16, content_h, 42);
    }

    // Clean, clutter-free footer: filename or "N selected" on left, single M badge on right
    api.fill_rect(0, 53, 128, 11, COLOR_CLEAR);
    dither_rect(api, 0, 53, 128, 1, 8);
    if multi {
        let mut cnt = 0u16;
        let mut m = st.sel_mask;
        while m != 0 {
            cnt += (m & 1) as u16;
            m >>= 1;
        }
        let p = push_u16_dec(&mut st.fmt_buf, 0, cnt, 1);
        let p = copy_bytes(&mut st.fmt_buf, p, b" selected");
        api.draw_text(3, 61, subslice(&st.fmt_buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    } else {
        let sel_name = unsafe { st.names.get_unchecked(st.sel as usize) };
        let nlen = cstr_len(sel_name).min(16);
        api.draw_text(3, 61, subslice(sel_name, 0, nlen), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    }
    let right_lbl: &[u8] = if st.pick_mode != 0 {
        b"Pick"
    } else if multi {
        b"Mark"
    } else {
        b"View"
    };
    draw_key_badge_right(api, 125, 55, b"M", right_lbl);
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
