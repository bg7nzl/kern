//! P1 v2 Block 2 (`PAGE_VIEW`): Full-Screen Image Viewer with Smooth Slide & Auto-Hiding HUD Bar.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_TOMTHUMB, KrxApiTable, krx_entry,
};
use shared::*;

fn render_view(api: &KrxApiTable, st: &mut GalleryState) {
    let idx = (st.sel as usize).min(MAX_IMAGES - 1);
    if st.img_loaded == 0 && st.count > 0 {
        let plen = build_entry_path(st, idx);
        let n = api.read_file(subslice(&st.path_buf, 0, plen), &mut st.io_buf);
        st.img_loaded = if n > 0 {
            unsafe { *st.sizes.get_unchecked_mut(idx) = (n as usize).min(1056) as u16 };
            1
        } else {
            2
        };
    }
    let fbp = fb_ptr(api);
    if !fbp.is_null() {
        let fb = unsafe { &mut *(fbp as *mut [u8; 1024]) };
        if st.img_loaded == 1 && st.count > 0 {
            let slen = unsafe { *st.sizes.get_unchecked(idx) } as usize;
            let fmt = if st.from_intent != 0 {
                st.intent_fmt
            } else {
                unsafe { *st.fmts.get_unchecked(idx) }
            };
            let _ = decode_to_fb(&st.io_buf, slen, fmt, fb);
        } else {
            fill_bytes(fb, 0);
        }
        let inv = if st.invert != 0 { 0xFFu8 } else { 0x00u8 };
        let sx = st.slide_x;
        if inv != 0 || sx != 0 {
            let mut page = 0usize;
            while page < 8 {
                let base = page << 7;
                if sx > 0 {
                    let s = (sx as usize).min(128);
                    let mut x = 128usize;
                    while x > s {
                        x -= 1;
                        let v = byte_at(fb, base + x - s) ^ inv;
                        set_byte(fb, base + x, v);
                    }
                    let mut z = 0usize;
                    while z < s {
                        set_byte(fb, base + z, 0);
                        z += 1;
                    }
                } else if sx < 0 {
                    let s = ((-sx) as usize).min(128);
                    let mut x = 0usize;
                    while x + s < 128 {
                        let v = byte_at(fb, base + x + s) ^ inv;
                        set_byte(fb, base + x, v);
                        x += 1;
                    }
                    while x < 128 {
                        set_byte(fb, base + x, 0);
                        x += 1;
                    }
                } else if inv != 0 {
                    let mut x = 0usize;
                    while x < 128 {
                        let v = byte_at(fb, base + x) ^ inv;
                        set_byte(fb, base + x, v);
                        x += 1;
                    }
                }
                page += 1;
            }
        }
    }

    // Smoothly sliding bottom HUD bar (hud_y: 0 = fully shown at y=54, 12 = hidden off-screen)
    if st.hud_y < 11 && st.count > 0 {
        let by = 54 + st.hud_y;
        api.fill_rect(0, by, 128, 10, COLOR_FILL);
        let ty = by + 8;
        let nm: &[u8] = if st.from_intent != 0 {
            let plen = st.intent_len as usize;
            let mut start = 0usize;
            let mut k = 0usize;
            while k < plen {
                if byte_at(&st.path_buf, k) == b'/' {
                    start = k + 1;
                }
                k += 1;
            }
            subslice(&st.path_buf, start, plen)
        } else {
            let name = unsafe { st.names.get_unchecked(idx) };
            subslice(name, 0, cstr_len(name))
        };
        let mut p = if st.count > 1 { copy_bytes(&mut st.fmt_buf, 0, b"< ") } else { 0 };
        p = copy_bytes(&mut st.fmt_buf, p, subslice(nm, 0, nm.len().min(13)));
        api.draw_text(2, ty, subslice(&st.fmt_buf, 0, p), FONT_TOMTHUMB, COLOR_CLEAR, ALIGN_LEFT);

        let mut r = push_u16_dec(&mut st.fmt_buf, 0, (st.sel + 1) as u16, 1);
        set_byte(&mut st.fmt_buf, r, b'/');
        r = push_u16_dec(&mut st.fmt_buf, r + 1, st.count as u16, 1);
        r = copy_bytes(&mut st.fmt_buf, r, if st.count > 1 { b" >" } else { b" [M]" });
        api.draw_text(126, ty, subslice(&st.fmt_buf, 0, r), FONT_TOMTHUMB, COLOR_CLEAR, ALIGN_RIGHT);
    }
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut GalleryState) };
    render_view(api, st);
    1
}

krx_entry!(page_entry);
