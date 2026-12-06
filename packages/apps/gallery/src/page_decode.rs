//! P1 v2 Block 4 (`PAGE_DECODE`): Dedicated Multi-Format Image Validator, Decoder & Thumbnailer.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, krx_entry};
use shared::*;

fn load_and_decode(api: &KrxApiTable, st: &mut GalleryState, idx: usize, for_thumb: bool) -> u32 {
    if idx >= st.count as usize {
        return 0;
    }
    let plen = build_entry_path(st, idx);
    let n = api.read_file(subslice(&st.path_buf, 0, plen), &mut st.io_buf);
    let fbp = fb_ptr(api);
    if n <= 0 || fbp.is_null() {
        if for_thumb {
            unsafe { *st.thumb_ready.get_unchecked_mut(idx) = 2 };
        } else {
            st.img_err = ERR_READ;
            st.img_loaded = 2;
        }
        return 0;
    }
    let slen = (n as usize).min(1032);
    let fmt = if !for_thumb && st.from_intent != 0 {
        st.intent_fmt
    } else {
        unsafe { *st.fmts.get_unchecked(idx) }
    };
    let fb = unsafe { &mut *(fbp as *mut [u8; 1024]) };
    let err = decode_to_fb(&st.io_buf, slen, fmt, fb);
    if for_thumb {
        if err == ERR_NONE {
            let dst = unsafe { st.thumbs.get_unchecked_mut(idx) };
            downscale_fb_to_thumb(fb, dst);
            unsafe { *st.thumb_ready.get_unchecked_mut(idx) = 1 };
        } else {
            unsafe { *st.thumb_ready.get_unchecked_mut(idx) = 2 };
        }
    } else {
        st.img_err = err;
        st.img_loaded = if err == ERR_NONE { 1 } else { 2 };
    }
    1
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut GalleryState) };
    if cmd == 0 {
        let idx = (st.sel as usize).min(MAX_IMAGES - 1);
        load_and_decode(api, st, idx, false)
    } else {
        load_and_decode(api, st, (cmd - 1) as usize, true)
    }
}

krx_entry!(page_entry);
