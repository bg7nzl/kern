//! P1 v2 Block 1 (`PAGE_GRID`): 3 Animated Layouts (Grid / Large / List), Multi-Select & Native Badges.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB,
    KrxApiTable, krx_entry,
};
use shared::*;

fn draw_check(api: &KrxApiTable, x: i16, y: i16, checked: bool) {
    api.fill_rect(x, y, 6, 6, COLOR_CLEAR);
    api.draw_rect(x, y, 6, 6, COLOR_FILL);
    if checked {
        api.fill_rect(x + 2, y + 2, 2, 2, COLOR_FILL);
    }
}

fn render_grid(api: &KrxApiTable, st: &mut GalleryState) {
    if st.count == 0 {
        api.draw_text(64, 24, b"No images yet", FONT_MUMATRIX, COLOR_FILL, ALIGN_CENTER);
        api.draw_text(64, 35, b"Bind Screenshot in", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
        api.draw_text(64, 43, b"Settings > Buttons", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
        dither_rect(api, 0, 53, 128, 1, 8);
        draw_key_badge(api, 3, 55, b"*", b"Opts");
        draw_key_badge_right(api, 125, 55, b"E", b"Back");
        return;
    }

    let layout = st.layout_mode;
    let multi = st.sel_mask != 0;

    // 1. Animated gliding selection frame
    let sx = st.sel_x;
    let sy = st.sel_y - st.cur_y;
    if layout == LAYOUT_LIST {
        if sy >= 8 && sy + 12 <= 53 {
            api.fill_rect(2, sy - 1, 122, 13, COLOR_FILL);
            api.clear_corners(2, sy - 1, 122, 13);
        }
    } else if layout == LAYOUT_LARGE {
        if sy >= 8 && sy + 36 <= 53 {
            api.fill_rect(sx - 2, sy - 2, 58, 39, COLOR_FILL);
            api.fill_rect(sx, sy, 54, 35, COLOR_CLEAR);
        }
    } else if sy >= 8 && sy + 18 <= 53 {
        api.fill_rect(sx - 2, sy - 2, 40, 22, COLOR_FILL);
        api.fill_rect(sx + 1, sy + 1, 34, 16, COLOR_CLEAR);
    }

    // 2. Render items in active layout (Grid 3x2, Large 2x1, or List)
    let mut i = 0u8;
    while i < st.count {
        let ready = unsafe { *st.thumb_ready.get_unchecked(i as usize) };
        let checked = (st.sel_mask & (1u8 << (i & 7))) != 0;
        let is_sel = i == st.sel;
        if layout == LAYOUT_LIST {
            let ty = 10 + (i as i16) * 14 - st.cur_y;
            if ty >= 9 && ty + 11 <= 53 {
                let fg = if is_sel { COLOR_CLEAR } else { COLOR_FILL };
                let name = unsafe { st.names.get_unchecked(i as usize) };
                let nlen = cstr_len(name).min(15);
                if multi {
                    draw_check(api, 5, ty + 2, checked);
                    api.draw_text(14, ty + 8, subslice(name, 0, nlen), FONT_TOMTHUMB, fg, ALIGN_LEFT);
                } else {
                    api.draw_text(5, ty + 8, subslice(name, 0, nlen), FONT_TOMTHUMB, fg, ALIGN_LEFT);
                }
                let tag: &[u8] = if ready == 2 {
                    b"ERR"
                } else if unsafe { *st.dirs.get_unchecked(i as usize) } == 1 {
                    b"SPLASH"
                } else {
                    b"MEDIA"
                };
                api.draw_text(121, ty + 8, tag, FONT_TOMTHUMB, fg, ALIGN_RIGHT);
            }
        } else if layout == LAYOUT_LARGE {
            let col = (i & 1) as i16;
            let row = (i >> 1) as i16;
            let tx = 5 + col * 60;
            let ty = 10 + row * 40 - st.cur_y;
            if ty >= 9 && ty + 35 <= 53 {
                if !is_sel {
                    api.draw_rect(tx, ty, 54, 35, COLOR_FILL);
                }
                if ready == 1 {
                    let bmp = unsafe { st.thumbs.get_unchecked(i as usize) };
                    api.draw_bitmap(tx + 11, ty + 4, THUMB_W as u8, THUMB_H as u8, bmp);
                } else {
                    let tag: &[u8] = if ready == 2 { b"!" } else { b"..." };
                    api.draw_text(tx + 27, ty + 15, tag, FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
                }
                let name = unsafe { st.names.get_unchecked(i as usize) };
                api.draw_text(tx + 27, ty + 31, subslice(name, 0, cstr_len(name).min(11)), FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
                if multi {
                    draw_check(api, tx + 2, ty + 2, checked);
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
            if ty >= 9 && ty + 18 <= 52 {
                if !is_sel {
                    api.draw_rect(tx, ty, 36, 18, COLOR_FILL);
                }
                if ready == 1 {
                    let bmp = unsafe { st.thumbs.get_unchecked(i as usize) };
                    api.draw_bitmap(tx + 2, ty + 1, THUMB_W as u8, THUMB_H as u8, bmp);
                } else {
                    let tag: &[u8] = if ready == 2 { b"!" } else { b"..." };
                    api.draw_text(tx + 18, ty + 11, tag, FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
                }
                if multi {
                    draw_check(api, tx + 1, ty + 1, checked);
                }
            }
        }
        i += 1;
    }

    // Top mask so scrolled tiles never overlap the status bar
    api.fill_rect(0, 0, 128, 8, COLOR_CLEAR);

    // Dithered footer bar with canonical Kern keycap badges
    api.fill_rect(0, 53, 128, 11, COLOR_CLEAR);
    dither_rect(api, 0, 53, 128, 1, 8);
    draw_key_badge(api, 3, 55, b"*", b"Opts");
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
