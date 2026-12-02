//! P1 v2 Block 1 (`PAGE_CHOICES`): Canonical ABI Choice Pools, Category Hydrator & OptionSheet.
//!
//! Hydrates the active category/submenu's choice labels into `st.cache.raw[0..160]` once on entry
//! (or after selection), keeping `PAGE_CAT_RENDER` pure-RAM and comfortably `<= 2,048 B`.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, krx_entry, nth_packed_slice, prop};
use shared::*;

/// Compact list of `(item_idx, prop_id, choice_table_id)` for the 23 choice items.
/// Category items: `0..39`; Submenu items: `39 + sub_idx`.
const CHOICE_ITEMS: [(u8, u8, u8); 23] = [
    (0, prop::BACKLIGHT_TIME, CH_BL_TIME),
    (8, prop::KEY_BEEP, CH_KEY_BEEP),
    (13, prop::PTT_MODE, CH_PTT_MODE),
    (14, prop::AUTO_LOCK, CH_AUTO_LOCK),
    (15, prop::F_KEY_TIMEOUT, CH_F_TIMEOUT),
    (17, prop::BATTERY_TYPE, CH_BATT_K1),
    (18, prop::BATTERY_FORMAT, CH_BATT_FMT),
    (19, prop::AUTO_POWER_OFF, CH_AUTO_OFF),
    (26, prop::LAUNCHER_STYLE, CH_LAUNCHER),
    (29, prop::STARTUP_APP, CH_STARTUP),
    (40, prop::BOOT_SPLASH_ANIM, CH_SPLASH_ANIM),
    (41, prop::BOOT_SPLASH_DURATION, CH_SPLASH_DUR),
    (43, prop::SHADING_MODE, CH_SHADING),
    (45, prop::REFRESH_RATE, CH_REFRESH),
    (47, prop::AUDIO_PROFILE, CH_AUDIO_PROF),
    (49, prop::HOLD_DELAY, CH_HOLD_DELAY),
    (50, prop::REPEAT_RATE, CH_REPEAT),
    (53, prop::NAV_LAYOUT, CH_NAV_LAYOUT),
    (54, prop::POWER_PROFILE, CH_PWR_PROF),
    (59, prop::PAGER_POLICY, CH_PAGER),
    (60, prop::SWAP_POLICY, CH_SWAP),
    (65, prop::CPU_CLOCK, CH_CPU_CLK),
    (66, prop::UART_BAUD, CH_UART_BAUD),
];

const CHOICE_SRCS: [&[u8]; 24] = [
    prop::options::BACKLIGHT_TIME.as_bytes(),
    prop::options::SHADING.as_bytes(),
    b"Quiet\0Std\0Turbo\0Ultra\0",
    prop::options::KEY_BEEP.as_bytes(),
    prop::options::AUDIO_PROFILE.as_bytes(),
    prop::options::PTT_MODE.as_bytes(),
    prop::options::AUTO_LOCK.as_bytes(),
    prop::options::F_KEY_TIMEOUT.as_bytes(),
    prop::options::BATTERY_K1.as_bytes(),
    prop::options::BATTERY_K5.as_bytes(),
    prop::options::BATTERY_FORMAT.as_bytes(),
    prop::options::AUTO_POWER_OFF.as_bytes(),
    prop::options::LAUNCHER_STYLE.as_bytes(),
    prop::options::STARTUP_APP.as_bytes(),
    b"Balanced\0Fast\0Max Cache\0",
    b"Off\0RAM LZSS\0Flash\0",
    prop::options::CPU_CLOCK_72.as_bytes(),
    prop::options::UART_BAUD.as_bytes(),
    prop::options::BOOT_ANIM.as_bytes(),
    prop::options::SPLASH_TIME.as_bytes(),
    prop::options::HOLD_DELAY.as_bytes(),
    prop::options::REPEAT_RATE.as_bytes(),
    prop::options::POWER_PROFILE.as_bytes(),
    b"UV-K1\0UV-K5\0",
];

const CHOICE_BLOB_LEN: usize = {
    let mut n = 0usize;
    let mut i = 0usize;
    while i < CHOICE_SRCS.len() {
        n += CHOICE_SRCS[i].len();
        i += 1;
    }
    n
};

const CHOICE_PACK: ([u8; CHOICE_BLOB_LEN], [u16; 25]) = {
    let mut blob = [0u8; CHOICE_BLOB_LEN];
    let mut offs = [0u16; 25];
    let mut pos = 0usize;
    let mut i = 0usize;
    while i < CHOICE_SRCS.len() {
        offs[i] = pos as u16;
        let s = CHOICE_SRCS[i];
        let mut j = 0usize;
        while j < s.len() {
            blob[pos] = s[j];
            pos += 1;
            j += 1;
        }
        i += 1;
    }
    offs[24] = pos as u16;
    (blob, offs)
};

#[inline(never)]
fn choice_table(id: u8) -> &'static [u8] {
    let idx = (id as usize).min(23);
    let a = unsafe { *CHOICE_PACK.1.get_unchecked(idx) } as usize;
    let b = unsafe { *CHOICE_PACK.1.get_unchecked(idx + 1) } as usize;
    unsafe { core::slice::from_raw_parts(CHOICE_PACK.0.as_ptr().add(a), b - a) }
}

#[inline(never)]
fn resolve_choice(meta: u8, raw: u8, is_k1: bool) -> (u8, u8) {
    if meta != CH_BATT_K1 {
        return (meta, raw);
    }
    if is_k1 {
        (CH_BATT_K1, if raw >= 3 { (raw - 3).min(2) } else { raw.min(2) })
    } else {
        (CH_BATT_K5, if raw <= 2 { raw } else if raw == 5 { 3 } else { 0 })
    }
}

#[inline(never)]
fn hydrate(api: &KrxApiTable, st: &mut SharedState) {
    let lo = if st.view == VIEW_SUBMENU { 39u8.saturating_add(st.slice_start) } else { st.slice_start };
    let hi = lo.saturating_add(st.slice_count);
    let k1 = st.is_k1();
    let dst = subslice_mut(st.raw_mut(), 0, 160);
    fill_bytes(dst, 0);
    let mut pos = 0usize;
    let mut i = 0usize;
    while i < CHOICE_ITEMS.len() {
        let (idx, pid, tid) = unsafe { *CHOICE_ITEMS.get_unchecked(i) };
        if idx >= lo && idx < hi {
            let (rt, ord) = resolve_choice(tid, api.prop_get(pid), k1);
            let s = nth_packed_slice(choice_table(rt), ord);
            pos = copy_bytes(dst, pos, s);
            set_byte(dst, pos, 0);
            pos = (pos + 1).min(159);
        }
        i += 1;
    }
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SharedState) };
    match cmd as u8 {
        CMD_CH_HYDRATE => {
            hydrate(api, st);
            return st.arg0 as u32;
        }
        CMD_CH_OPEN => {
            let raw = api.prop_get(st.choice_prop);
            let (tid, ord) = resolve_choice(st.choice_meta, raw, st.is_k1());
            let olen = copy_bytes(&mut st.sheet_buf, 0, choice_table(tid));
            api.show_sheet(
                MODAL_CHOICE,
                subslice(&st.sheet_title, 0, st.sheet_tlen as usize),
                subslice(&st.sheet_buf, 0, olen),
                ord,
                true,
            );
        }
        CMD_CH_APPLY => {
            let pick = st.arg0;
            let val = if st.choice_meta == CH_BATT_K1 {
                if st.is_k1() {
                    if pick < 2 { pick + 3 } else { 5 }
                } else if pick <= 2 {
                    pick
                } else {
                    5
                }
            } else {
                pick
            };
            if api.pref_set(st.choice_prop, val) {
                st.dirty = 1;
            }
            hydrate(api, st);
        }
        _ => {}
    }
    0
}

krx_entry!(page_entry);
