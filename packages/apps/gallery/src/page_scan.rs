//! P1 v2 Block 0 (`PAGE_SCAN`): Media Directory Scanner & Incremental Thumbnail Decoder.
#![no_std]
#![no_main]

mod shared;

use core::mem::MaybeUninit;
use kern_sdk::{KrxApiTable, KrxDirEntry, krx_entry};
use shared::*;

fn scan_media_dir(api: &KrxApiTable, st: &mut GalleryState) {
    st.count = 0;
    st.thumb_cursor = 0;
    let mut ent_u = MaybeUninit::<KrxDirEntry>::uninit();
    let ent = unsafe { ent_u.assume_init_mut() };
    let mut off = 0u32;
    while (st.count as usize) < MAX_IMAGES
        && api.list_dir_page(b"/user/media", off, core::slice::from_mut(ent)) > 0
    {
        off += 1;
        if ent.is_dir != 0 {
            continue;
        }
        let fmt = detect_ext(&ent.name);
        if fmt == 0xFF {
            continue;
        }
        let idx = st.count as usize;
        let dst = unsafe { st.names.get_unchecked_mut(idx) };
        fill_bytes(dst, 0);
        // Strip leading path if list_dir_page returned full path
        let mut start = 0usize;
        let mut len = 0usize;
        while len < 24 && byte_at(&ent.name, len) != 0 {
            if byte_at(&ent.name, len) == b'/' {
                start = len + 1;
            }
            len += 1;
        }
        let short = subslice(&ent.name, start, len);
        let _ = copy_bytes(dst, 0, subslice(short, 0, short.len().min(15)));
        unsafe {
            *st.sizes.get_unchecked_mut(idx) = ent.size.min(65535) as u16;
            *st.fmts.get_unchecked_mut(idx) = fmt;
            *st.thumb_ready.get_unchecked_mut(idx) = 0;
        }
        st.count += 1;
    }
    if st.sel >= st.count && st.count > 0 {
        st.sel = st.count - 1;
    } else if st.count == 0 {
        st.sel = 0;
    }
}

fn decode_one_thumb(api: &KrxApiTable, st: &mut GalleryState, idx: usize) {
    if idx >= st.count as usize {
        return;
    }
    let name = unsafe { *st.names.get_unchecked(idx) };
    let fmt = unsafe { *st.fmts.get_unchecked(idx) };
    let plen = build_media_path(&mut st.path_buf, &name);
    let n = api.read_file(subslice(&st.path_buf, 0, plen), &mut st.io_buf);
    let fb = fb_ptr(api);
    if n > 0 && !fb.is_null() {
        // Use the live framebuffer as a zero-BSS decode scratchpad (page_grid clears it before render)
        let fb = unsafe { &mut *(fb as *mut [u8; 1024]) };
        if decode_to_fb(&st.io_buf, n as usize, fmt, fb) {
            let dst = unsafe { st.thumbs.get_unchecked_mut(idx) };
            downscale_fb_to_thumb(fb, dst);
            unsafe { *st.thumb_ready.get_unchecked_mut(idx) = 1 };
        }
    }
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut GalleryState) };
    if cmd == 0 {
        scan_media_dir(api, st);
    } else {
        decode_one_thumb(api, st, (cmd - 1) as usize);
    }
    1
}

krx_entry!(page_entry);
