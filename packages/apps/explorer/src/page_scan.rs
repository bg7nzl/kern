//! P1 Block 0: Hierarchical Directory Scanner for `explorer.krx`.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, KrxDirEntry, icon, krx_entry, nth_packed_slice};
use shared::*;

fn count_dir_entries(api: &KrxApiTable, dir_name: &[u8]) -> u32 {
    let mut path = [0u8; 16];
    set_byte(&mut path, 0, b'/');
    let end = copy_bytes(&mut path, 1, dir_name);
    let p = subslice(&path, 0, end);
    let mut ent = KrxDirEntry {
        name: [0; 24],
        size: 0,
        is_dir: 0,
        reserved: [0; 3],
    };
    let mut off = 0u32;
    while off < 64 && api.list_dir_page(p, off, core::slice::from_mut(&mut ent)) > 0 {
        off += 1;
    }
    off
}

fn scan_dir(api: &KrxApiTable, st: &mut State) {
    st.count = 0;
    st.total_bytes = 0;

    if st.cur_dir_len == 0 {
        let mut i = 0u8;
        while i < ROOT_DIR_COUNT {
            let nm = nth_packed_slice(ROOT_DIRS, i);
            let dst = unsafe { st.items.get_unchecked_mut(st.count as usize) };
            fill_bytes(&mut dst.name, 0);
            let _ = copy_bytes(&mut dst.name, 0, nm);
            dst.size = count_dir_entries(api, nm);
            dst.is_dir = 1;
            dst.icon_id = icon::FILE_FOLDER;
            st.count += 1;
            i += 1;
        }
    } else {
        let dir = subslice(&st.cur_dir, 0, st.cur_dir_len as usize);
        let mut ent = KrxDirEntry {
            name: [0; 24],
            size: 0,
            is_dir: 0,
            reserved: [0; 3],
        };
        let mut off = 0u32;
        while (st.count as usize) < MAX_ITEMS
            && api.list_dir_page(dir, off, core::slice::from_mut(&mut ent)) > 0
        {
            off += 1;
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
            if short.is_empty() {
                continue;
            }
            let dst = unsafe { st.items.get_unchecked_mut(st.count as usize) };
            fill_bytes(&mut dst.name, 0);
            let _ = copy_bytes(&mut dst.name, 0, short);
            dst.size = ent.size;
            dst.is_dir = ent.is_dir;
            dst.icon_id = icon_for_entry(short, ent.is_dir != 0);
            st.total_bytes = st.total_bytes.saturating_add(ent.size);
            st.count += 1;
        }
        // Sort folders first (insertion sort preserving relative order)
        let n = st.count as usize;
        let mut i = 1usize;
        while i < n {
            let cur = unsafe { *st.items.get_unchecked(i) };
            if cur.is_dir != 0 {
                let mut j = i;
                while j > 0 && unsafe { st.items.get_unchecked(j - 1).is_dir } == 0 {
                    let prev = unsafe { *st.items.get_unchecked(j - 1) };
                    unsafe { *st.items.get_unchecked_mut(j) = prev };
                    j -= 1;
                }
                unsafe { *st.items.get_unchecked_mut(j) = cur };
            }
            i += 1;
        }
    }

    st.sel = 0;
    st.top = 0;
    st.cur_y = 0;
    st.target_y = 0;
}

fn page_entry(_cmd: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    scan_dir(api, unsafe { &mut *(param as *mut State) });
    1
}

krx_entry!(page_entry);
