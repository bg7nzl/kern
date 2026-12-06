//! P1 v2 Block 3 (`PAGE_OPS`): PackBits RLE Screenshot Capture, Action Sheet, Splash & Delete.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, KrxDirEntry, krx_entry};
use shared::*;

/// PackBits RLE compress a 1024 B ST7565 framebuffer into `KRIM` format (`out`).
fn encode_krim_rle(fb: &[u8], out: &mut [u8; 1056]) -> usize {
    let _ = copy_bytes(out, 0, b"KRIM\x80\x40\x01\x00");

    let mut si = 0usize;
    let mut di = 8usize;
    while si < 1024 && di + 2 < out.len() {
        let b0 = byte_at(fb, si);
        let mut run = 1usize;
        while si + run < 1024 && run < 128 && byte_at(fb, si + run) == b0 {
            run += 1;
        }
        if run >= 3 {
            // Repeat run: header = (1 - run) as i8 as u8
            set_byte(out, di, (1i16 - run as i16) as i8 as u8);
            set_byte(out, di + 1, b0);
            di += 2;
            si += run;
        } else {
            // Literal run until next >=3 repeat or 128 bytes
            let start = si;
            let mut lit = 0usize;
            while si < 1024 && lit < 128 {
                if si + 2 < 1024
                    && byte_at(fb, si) == byte_at(fb, si + 1)
                    && byte_at(fb, si) == byte_at(fb, si + 2)
                {
                    break;
                }
                si += 1;
                lit += 1;
            }
            if di + 1 + lit >= out.len() {
                break;
            }
            set_byte(out, di, (lit - 1) as u8);
            di += 1;
            let mut k = 0usize;
            while k < lit {
                set_byte(out, di, byte_at(fb, start + k));
                di += 1;
                k += 1;
            }
        }
    }
    // Fallback to raw KRIM if RLE somehow expanded past 1032 B
    if di > 1032 {
        set_byte(out, 6, 0);
        let _ = copy_bytes(out, 8, fb);
        return 1032;
    }
    di
}

fn capture_screenshot(api: &KrxApiTable, st: &mut GalleryState) {
    let fbp = fb_ptr(api);
    if fbp.is_null() {
        api.show_toast(b"Capture failed", 900);
        return;
    }
    let fb_slice = unsafe { core::slice::from_raw_parts(fbp, 1024) };
    let out_len = encode_krim_rle(fb_slice, &mut st.io_buf);

    // Find next free slot shot_00.rle .. shot_99.rle
    let mut existing = 0u16;
    let mut ent = core::mem::MaybeUninit::<KrxDirEntry>::uninit();
    let ent_ref = unsafe { ent.assume_init_mut() };
    let mut off = 0u32;
    while api.list_dir_page(b"/user/media", off, core::slice::from_mut(ent_ref)) > 0 {
        off += 1;
        existing = if existing >= 99 { 0 } else { existing + 1 };
    }
    let idx = existing;
    let mut p = copy_bytes(&mut st.path_buf, 0, b"/user/media/shot_");
    p = push_u16_dec(&mut st.path_buf, p, idx, 2);
    p = copy_bytes(&mut st.path_buf, p, b".rle");

    let ok = api.write_file(subslice(&st.path_buf, 0, p), subslice(&st.io_buf, 0, out_len));
    if ok {
        api.play_beep(2);
        api.show_toast(b"Screenshot saved", 1000);
    } else {
        api.show_toast(b"Storage full!", 1000);
    }
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut GalleryState) };
    match cmd as u8 {
        CMD_OPS_CAPTURE => {
            capture_screenshot(api, st);
        }
        CMD_OPS_SHEET => {
            let tlen = copy_bytes(&mut st.sheet_buf, 0, b"Image Options");
            let oend = copy_bytes(
                &mut st.sheet_buf,
                20,
                b"Invert Colors\0Set Boot Splash\0Delete Image\0Refresh\0",
            );
            api.show_sheet(
                MODAL_ACTIONS,
                subslice(&st.sheet_buf, 0, tlen),
                subslice(&st.sheet_buf, 20, oend),
                0,
                false,
            );
        }
        CMD_OPS_SPLASH => {
            let fbp = fb_ptr(api);
            let ok = if !fbp.is_null() {
                let fb_slice = unsafe { core::slice::from_raw_parts(fbp, 1024) };
                api.write_file(b"/sys/splash.raw", fb_slice)
            } else {
                false
            };
            api.show_toast(
                if ok { b"Boot splash updated" } else { b"Splash write failed" },
                1100,
            );
        }
        CMD_OPS_ASK_DEL => {
            api.show_confirm(
                MODAL_DELETE,
                b"Delete Image?",
                b"Remove this image permanently?",
                b"Delete",
                b"Cancel",
                1200,
            );
        }
        CMD_OPS_DO_DEL => {
            if st.count > 0 {
                let name = unsafe { *st.names.get_unchecked(st.sel as usize) };
                let plen = build_media_path(&mut st.path_buf, &name);
                let ok = api.remove_file(subslice(&st.path_buf, 0, plen));
                api.show_toast(if ok { b"Image deleted" } else { b"Delete failed" }, 1000);
            }
        }
        _ => {}
    }
    1
}

krx_entry!(page_entry);
