//! P1 v2 Block 0 (`PAGE_SCAN`): Reads KernFS Stats & Recursive Partition Usage.
#![no_std]
#![no_main]

mod shared;

use core::mem::MaybeUninit;
use kern_sdk::{KrxApiTable, KrxDirEntry, KrxFsReq, Op, krx_entry, nth_packed_slice};
use shared::*;

fn scan_dir_into(api: &KrxApiTable, dir: &[u8], ent: &mut KrxDirEntry, out_bytes: &mut u32, out_files: &mut u16) {
    let mut off = 0u32;
    while api.list_dir_page(dir, off, core::slice::from_mut(ent)) > 0 {
        off += 1;
        if ent.is_dir == 0 {
            *out_bytes = out_bytes.saturating_add(ent.size);
            *out_files = out_files.saturating_add(1);
        }
    }
}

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

    // 2. Scan all partitions + known subdirs using a single 32-byte KrxDirEntry
    let mut i = 0usize;
    while i < BUCKET_COUNT {
        unsafe {
            *st.dir_bytes.get_unchecked_mut(i) = 0;
            *st.dir_files.get_unchecked_mut(i) = 0;
        }
        i += 1;
    }
    st.total_file_bytes = 0;
    st.scanned_files = 0;

    // 8 scanned paths mapped into 5 buckets:
    // 0:Apps, 1:User, 2:Prefs(/pref + /pref/app), 3:System(/sys + /sys/log), 4:Other(/log + /ext)
    const PATHS: &[u8] = b"/apps\0/user\0/pref\0/pref/app\0/sys\0/sys/log\0/log\0/ext\0";
    const BUCKETS: [u8; 8] = [0, 1, 2, 2, 3, 3, 4, 4];

    let mut ent_u = MaybeUninit::<KrxDirEntry>::uninit();
    let ent = unsafe { ent_u.assume_init_mut() };
    let mut p = 0u8;
    while p < 8 {
        let dir = nth_packed_slice(PATHS, p);
        let b = unsafe { *BUCKETS.get_unchecked(p as usize) } as usize;
        let mut bytes = 0u32;
        let mut files = 0u16;
        scan_dir_into(api, dir, ent, &mut bytes, &mut files);
        unsafe {
            *st.dir_bytes.get_unchecked_mut(b) = (*st.dir_bytes.get_unchecked(b)).saturating_add(bytes);
            *st.dir_files.get_unchecked_mut(b) = (*st.dir_files.get_unchecked(b)).saturating_add(files);
        }
        st.total_file_bytes = st.total_file_bytes.saturating_add(bytes);
        st.scanned_files = st.scanned_files.saturating_add(files);
        p += 1;
    }
    0
}

krx_entry!(page_entry);
