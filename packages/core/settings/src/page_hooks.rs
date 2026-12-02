//! P1 v2 Block 11 (`PAGE_HOOKS`): One-Time Cached Inter-App Extension Hook Discovery (`scope::HOOK`).
//!
//! Scans `/apps` ONCE per Settings session into `st.hooks[0..all_hook_count]`, then filters
//! per-category in SRAM in O(N) with zero SPI flash I/O on category/submenu transitions.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, hook_id, krx_entry, scan_hooks};
use shared::*;

const CAT_HOOK_IDS: [u16; 9] = [
    hook_id(b"settings.display"),
    hook_id(b"settings.audio"),
    hook_id(b"settings.buttons"),
    hook_id(b"settings.battery"),
    hook_id(b"settings.device"),
    hook_id(b"settings.apps"),
    hook_id(b"settings.language"),
    hook_id(b"settings.system"),
    hook_id(b"settings.security"),
];

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SharedState) };
    if st.hooks_scanned == 0 {
        st.all_hook_count = scan_hooks(api, 0, &mut st.hooks) as u8;
        st.hooks_scanned = 1;
    }
    if st.view == VIEW_HOME {
        return 0;
    }
    let target = unsafe { *CAT_HOOK_IDS.get_unchecked((st.cat_idx as usize).min(8)) };
    let all = (st.all_hook_count as usize).min(MAX_CAT_HOOKS);
    let mut matched = 0usize;
    let mut i = 0usize;
    while i < all {
        if unsafe { st.hooks.get_unchecked(i) }.hook_id == target {
            unsafe { *st.cat_hook_map.get_unchecked_mut(matched) = i as u8 };
            matched += 1;
        }
        i += 1;
    }
    st.hook_count = matched as u8;
    let total = st.slice_count + st.hook_count;
    scroll_adjust(st, st.sel.min(total.saturating_sub(1)), total, false);
    chain_page(PAGE_CHOICES, CMD_CH_HYDRATE, 0)
}

krx_entry!(page_entry);
