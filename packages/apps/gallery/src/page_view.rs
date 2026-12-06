//! P1 v2 Block 2 (`PAGE_VIEW`): Full-Screen Multi-Format Image Viewer with Smooth Slide & HUD.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_TOMTHUMB, KrxApiTable, krx_entry,
};
use shared::*;

fn render_view(api: &KrxApiTable, st: &mut GalleryState) {
    if st.img_loaded == 0 && st.count > 0 {
        let idx = (st.sel as usize).min(MAX_IMAGES - 1);
        let name = unsafe { *st.names.get_unchecked(idx) };
        let plen = build_media_path(&mut st.path_buf, &name);
        let n = api.read_file(subslice(&st.path_buf, 0, plen), &mut st.io_buf);
        st.img_loaded = if n > 0 {
            // Stash read length in sizes[idx] (clamped) & mark loaded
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
            let idx = (st.sel as usize).min(MAX_IMAGES - 1);
            let slen = unsafe { *st.sizes.get_unchecked(idx) } as usize;
            let fmt = unsafe { *st.fmts.get_unchecked(idx) };
            let _ = decode_to_fb(&st.io_buf, slen, fmt, fb);
        } else {
            fill_bytes(fb, 0);
        }
        // Apply optional invert and horizontal slide-in wipe directly in-place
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

    if st.show_hud != 0 && st.count > 0 {
        let idx = st.sel as usize;
        // Crisp inverted bottom HUD bar (filename + index/count + M=Menu)
        api.fill_rect(0, 55, 128, 9, COLOR_FILL);
        let name = unsafe { st.names.get_unchecked(idx) };
        let nlen = cstr_len(name).min(14);
        api.draw_text(2, 62, subslice(name, 0, nlen), FONT_TOMTHUMB, COLOR_CLEAR, ALIGN_LEFT);

        let mut p = push_u16_dec(&mut st.fmt_buf, 0, (st.sel + 1) as u16, 1);
        set_byte(&mut st.fmt_buf, p, b'/');
        p = push_u16_dec(&mut st.fmt_buf, p + 1, st.count as u16, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b" [M]");
        api.draw_text(126, 62, subslice(&st.fmt_buf, 0, p), FONT_TOMTHUMB, COLOR_CLEAR, ALIGN_RIGHT);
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
