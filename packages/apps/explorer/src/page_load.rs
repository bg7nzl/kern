//! P1 Block 3: File Path Builder & Preview Loader for `explorer.krx`.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, krx_entry};
use shared::*;

fn page_entry(_cmd: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(param as *mut State) };
    let idx = (st.sel as usize).min(MAX_ITEMS - 1);
    let ent = unsafe { *st.items.get_unchecked(idx) };
    fill_bytes(&mut st.cur_path, 0);
    let mut p = 0usize;
    if st.cur_dir_len > 0 {
        p = copy_bytes(&mut st.cur_path, 0, subslice(&st.cur_dir, 0, st.cur_dir_len as usize));
    }
    set_byte(&mut st.cur_path, p, b'/');
    let end = copy_bytes(&mut st.cur_path, p + 1, cstr(&ent.name));
    st.cur_path_len = end as u8;
    st.detail_size = ent.size;
    st.is_dir_sel = ent.is_dir;

    fill_bytes(&mut st.preview, 0);
    st.preview_len = 0;
    if st.is_dir_sel == 0 {
        let path = subslice(&st.cur_path, 0, end);
        // Image viewing intent: open supported image/splash formats directly in Gallery
        if _cmd == CMD_LOAD_DETAIL
            && st.preview_off == 0
            && (ends_with_ci(path, b".rle")
                || ends_with_ci(path, b".bmp")
                || ends_with_ci(path, b".pbm")
                || ends_with_ci(path, b".raw")
                || ends_with_ci(path, b".fb")
                || ends_with_ci(path, b".spl")
                || ends_with_ci(path, b".kbm")
                || ends_with_ci(path, b".img"))
        {
            let _ = api.ipc_handoff_put(7, path);
            if api.launch_pkg(b"/apps/gallery.krx") {
                st.preview_mode = 255;
                return 1;
            }
        }
        let n = api.read_file_at(path, st.preview_off, &mut st.preview);
        if n > 0 {
            st.preview_len = (n as usize).min(160) as u8;
        }
    }
    1
}

krx_entry!(page_entry);
