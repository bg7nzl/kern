//! P1 v2 Block 0 (`PAGE_SCAN`): Reads KernFS Stats & Per-Directory Usage (`/apps`, `/user`, `/pref`, `/sys`).
#![no_std]
#![no_main]

mod shared;

use core::mem::MaybeUninit;
use kern_sdk::{KrxApiTable, KrxDirEntry, KrxFsReq, Op, krx_entry, nth_packed_slice};
use shared::*;

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut StorageState) };

    // 1. Query KernFS global stats (16 B)
    let mut raw_u = MaybeUninit::<[u8; 16]>::uninit();
    let raw = unsafe { &mut *raw_u.assume_init_mut() };
    let req = KrxFsReq {
        path: core::ptr::null(),
        buf: raw.as_mut_ptr(),
        offset: 0,
        len: 16,
        path_len: 0,
        extra: 0,
    };
    if api.call_op(Op::FsRead, 5, &raw const req as usize, 0) >= 16 {
        let u16_at = |o: usize| (byte_at(raw, o) as u16) | ((byte_at(raw, o + 1) as u16) << 8);
        st.ok = 1;
        st.total_sec = u16_at(0);
        st.used_sec = u16_at(2);
        st.free_sec = u16_at(4);
        st.recl_sec = u16_at(6);
        st.active_files = u16_at(8);
        st.wear = (byte_at(raw, 12) as u32)
            | ((byte_at(raw, 13) as u32) << 8)
            | ((byte_at(raw, 14) as u32) << 16)
            | ((byte_at(raw, 15) as u32) << 24);
    } else {
        st.ok = 0;
        return 0;
    }

    // 2. Stream per-directory usage using a single 32-byte KrxDirEntry (zero stack bloat)
    const DIRS: &[u8] = b"/apps\0/user\0/pref\0/sys\0";
    let mut ent_u = MaybeUninit::<KrxDirEntry>::uninit();
    let ent = unsafe { ent_u.assume_init_mut() };
    let mut d = 0u8;
    while d < 4 {
        let dir = nth_packed_slice(DIRS, d);
        let mut bytes = 0u32;
        let mut count = 0u16;
        let mut off = 0u32;
        while api.list_dir_page(dir, off, core::slice::from_mut(ent)) > 0 {
            off += 1;
            if ent.is_dir == 0 {
                bytes = bytes.saturating_add(ent.size);
                count = count.saturating_add(1);
            }
        }
        unsafe {
            *st.dir_bytes.get_unchecked_mut(d as usize) = bytes;
            *st.dir_files.get_unchecked_mut(d as usize) = count;
        }
        d += 1;
    }
    0
}

krx_entry!(page_entry);
