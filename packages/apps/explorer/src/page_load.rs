//! P1 Block 2: File Detail Loader for `explorer.krx`.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, krx_entry, nth_packed_slice};
use shared::*;

fn load_detail(api: &KrxApiTable, st: &mut State) {
    let idx = (st.sel as usize).min(MAX_ITEMS - 1);
    let ent = unsafe { *st.items.get_unchecked(idx) };
    let dir = nth_packed_slice(DIRS, st.dir_idx);
    fill_bytes(&mut st.cur_path, 0);
    let p = copy_bytes(&mut st.cur_path, 0, dir);
    set_byte(&mut st.cur_path, p, b'/');
    let end = copy_bytes(&mut st.cur_path, p + 1, cstr(&ent.name));
    st.cur_path_len = end as u8;
    st.detail_size = ent.size;
    st.is_dir_sel = ent.is_dir;
    fill_bytes(&mut st.preview, 0);
    st.preview_len = 0;
    if ent.is_dir == 0 {
        let path = subslice(&st.cur_path, 0, end);
        let n = api.read_file_at(path, 0, &mut st.preview);
        if n > 0 {
            st.preview_len = (n as usize).min(32) as u8;
        }
    }
}

fn page_entry(_cmd: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    load_detail(api, unsafe { &mut *(param as *mut State) });
    1
}

krx_entry!(page_entry);
