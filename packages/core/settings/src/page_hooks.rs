//! P1 v2 Block 11 (`PAGE_HOOKS`): Dynamic Inter-App Extension Hook Scanner (`scope::HOOK`).
//!
//! Discovers any installed `/apps/*.krx` or `/apps/*.mod` package declaring
//! `[[action]] hook = "settings.<category>"` with zero hardcoded paths.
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
    let target = unsafe { *CAT_HOOK_IDS.get_unchecked((st.cat_idx as usize).min(8)) };
    let mut hdr_scratch = [0u8; 384];
    let n = scan_hooks(api, target, &mut hdr_scratch, &mut st.hooks);
    st.hook_count = n as u8;
    let total = st.slice_count + st.hook_count;
    scroll_adjust(st, st.sel.min(total.saturating_sub(1)), total, false);
    chain_page(PAGE_CHOICES, CMD_CH_HYDRATE, 0)
}

krx_entry!(page_entry);
