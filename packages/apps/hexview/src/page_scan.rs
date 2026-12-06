//! P1 Block 0 (`page_scan`): Directory Scanner & File Opener for `hexview.krx`.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, KrxDirEntry, krx_entry, nth_packed_slice};
use shared::*;

fn scan_dir(api: &KrxApiTable, st: &mut State) {
    let dir = nth_packed_slice(DIRS, st.dir_idx);
    let mut ent = KrxDirEntry {
        name: [0; 24],
        size: 0,
        is_dir: 0,
        reserved: [0; 3],
    };
    st.file_count = 0;
    let mut off = 0u32;
    while (st.file_count as usize) < MAX_FILES
        && api.list_dir_page(dir, off, core::slice::from_mut(&mut ent)) > 0
    {
        off += 1;
        if ent.is_dir != 0 {
            continue;
        }
        let nm = cstr(&ent.name);
        let mut start = 0usize;
        let mut i = 0usize;
        while i < nm.len() {
            if byte_at(nm, i) == b'/' {
                start = i + 1;
            }
            i += 1;
        }
        let short = subslice(nm, start, nm.len());
        let dst = unsafe { st.files.get_unchecked_mut(st.file_count as usize) };
        fill_bytes(dst, 0);
        let _ = copy_bytes(dst, 0, short);
        unsafe {
            *st.sizes.get_unchecked_mut(st.file_count as usize) = ent.size;
        }
        st.file_count += 1;
    }
    st.sel = 0;
    st.top = 0;
    st.cur_y = 0;
    st.target_y = 0;
    set_title(api, dir);
}

fn open_selected(api: &KrxApiTable, st: &mut State) {
    if st.file_count == 0 {
        return;
    }
    let idx = (st.sel as usize).min(MAX_FILES - 1);
    let dir = nth_packed_slice(DIRS, st.dir_idx);
    let mut fbuf = [0u8; 20];
    let flen = copy_bytes(&mut fbuf, 0, cstr(unsafe { st.files.get_unchecked(idx) }));
    let fname = subslice(&fbuf, 0, flen);
    fill_bytes(&mut st.cur_path, 0);
    let p = copy_bytes(&mut st.cur_path, 0, dir);
    set_byte(&mut st.cur_path, p, b'/');
    let end = copy_bytes(&mut st.cur_path, p + 1, fname);
    st.cur_path_len = end as u8;
    st.file_size = unsafe { *st.sizes.get_unchecked(idx) };
    st.cursor = 0;
    st.mark_active = 0;
    st.view = 1;
    st.page_base = 0;
    fill_bytes(&mut st.page, 0);
    let path = subslice(&st.cur_path, 0, end);
    let _ = api.read_file_at(path, 0, &mut st.page);
    set_title(api, fname);
}

fn page_entry(cmd: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(param as *mut State) };
    if cmd == CMD_SCAN_DIR {
        scan_dir(api, st);
    } else if cmd == CMD_OPEN_SEL {
        open_selected(api, st);
    }
    1
}

krx_entry!(page_entry);
