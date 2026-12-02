//! P1 v2 Block 0 (`PAGE_CAT_RENDER`): 44-Item Top-Level Category Schema & Renderer (`<= 2,048 B`).
//!
//! Each item packs `(prop_or_act, (kind << 6) | meta)` into 2 bytes with `label_idx == i`.
//! Choice strings live in `st.cache.raw[0..160]` (hydrated once on entry by `PAGE_CHOICES`).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, SEC_FLAG_IS_SET, krx_entry, nth_packed_slice, prop};
use shared::*;

const UNIT_RAW: u8 = 0;
const UNIT_PCT: u8 = 1;

const fn tog(p: u8) -> [u8; 2] { [p, KIND_TOGGLE << 6] }
const fn num(p: u8, u: u8) -> [u8; 2] { [p, (KIND_NUM << 6) | u] }
const fn chc(p: u8, t: u8) -> [u8; 2] { [p, (KIND_CHOICE << 6) | t] }
const fn act(a: u8) -> [u8; 2] { [a, KIND_ACTION << 6] }

const ITEMS: [[u8; 2]; 44] = [
    // Display (0..6)
    chc(prop::BACKLIGHT_TIME, CH_BL_TIME),
    num(prop::BACKLIGHT_MAX, UNIT_RAW),
    num(prop::BACKLIGHT_MIN, UNIT_RAW),
    num(prop::CONTRAST, UNIT_PCT),
    act(ACT_SUB_SPLASH),
    act(ACT_SUB_DISP_TWEAKS),
    // Audio (6..12)
    num(prop::VOLUME, UNIT_RAW),
    num(prop::BEEP_GAIN, UNIT_RAW),
    chc(prop::KEY_BEEP, CH_KEY_BEEP),
    act(ACT_ASSET_ROGER),
    act(ACT_ASSET_JINGLE),
    act(ACT_SUB_AUDIO_TWEAKS),
    // Buttons (12..17)
    act(ACT_SHORTCUTS),
    chc(prop::PTT_MODE, CH_PTT_MODE),
    chc(prop::AUTO_LOCK, CH_AUTO_LOCK),
    chc(prop::F_KEY_TIMEOUT, CH_F_TIMEOUT),
    act(ACT_SUB_BTN_TWEAKS),
    // Battery (17..21)
    chc(prop::BATTERY_TYPE, CH_BATT_K1),
    chc(prop::BATTERY_FORMAT, CH_BATT_FMT),
    chc(prop::AUTO_POWER_OFF, CH_AUTO_OFF),
    act(ACT_SUB_BATT_TWEAKS),
    // Device (21..26)
    act(ACT_DEV_MODEL),
    act(ACT_DEV_OWNER),
    act(ACT_DEV_TAG),
    act(ACT_DEV_RADIO_ID),
    act(ACT_BANDPLANS),
    // Apps (26..32)
    act(ACT_INSTALLED_APPS),
    chc(prop::LAUNCHER_STYLE, CH_LAUNCHER),
    tog(prop::SHOW_NUMBERS),
    tog(prop::SHOW_LABELS),
    chc(prop::STARTUP_APP, CH_STARTUP),
    act(ACT_SUB_RUNTIME),
    // System (32..39)
    act(ACT_SYS_INFO),
    act(ACT_SYS_STORAGE),
    act(ACT_SYS_CALIB),
    act(ACT_SYS_DFU),
    act(ACT_SUB_SYS_TWEAKS),
    act(ACT_RESET_SETTINGS),
    act(ACT_REBOOT_RADIO),
    // Security (39..44)
    act(ACT_SEC_PASSCODE),
    act(ACT_SEC_EXPOSE),
    act(ACT_SEC_DIGITS),
    act(ACT_SEC_STEALTH),
    act(ACT_SEC_MAX_TRIES),
];

const LABELS: &[u8] = b"\
Backlight Time\0Max Brightness\0Min Brightness\0Contrast\0Boot Splash\0Tweaks\0\
AF Gain\0Beep Volume\0Key Beep\0Roger Beep\0Boot Jingle\0Tweaks\0\
Shortcuts\0PTT Mode\0Auto Lock\0Sticky F-Key\0Tweaks\0\
Capacity\0Status Bar\0Deep Sleep\0Tweaks\0\
Model\0Owner\0Tag\0Radio ID\0Bandplans\0\
Packages\0Launcher Style\0Key Badges\0App Titles\0Startup App\0Runtime\0\
System Info\0Storage\0Calibration\0DFU Update\0Tweaks\0Reset Settings\0Restart Radio\0\
Passcode\0Show Length\0Only Digits\0Dimmed\0Max Tries\0";

const NUM_BOUNDS: [[u8; 4]; 5] = {
    let mut out = [[0u8; 4]; 5];
    let mut k = 0usize;
    let mut i = 0usize;
    while i < ITEMS.len() {
        let [pid, km] = ITEMS[i];
        if (km >> 6) == KIND_NUM {
            let Some((min, max, step)) = prop::lookup_bounds(pid) else {
                panic!("missing Num prop bounds");
            };
            out[k] = [pid, min, max, step];
            k += 1;
        }
        i += 1;
    }
    assert!(k == 5);
    out
};

#[inline(never)]
fn num_bounds_u8(id: u8) -> (u8, u8, u8) {
    let mut i = 0usize;
    while i < NUM_BOUNDS.len() {
        let p = unsafe { *NUM_BOUNDS.get_unchecked(i) };
        if p[0] == id {
            return (p[1], p[2], p[3]);
        }
        i += 1;
    }
    (0, 100, 1)
}

#[inline(never)]
fn fmt_num<'a>(val: u16, unit: u8, buf: &'a mut [u8; 20]) -> &'a [u8] {
    let mut pos = push_u16_dec(buf, 0, val, 0);
    if unit == UNIT_PCT {
        pos = copy_bytes(buf, pos, b"%");
    }
    subslice(buf, 0, pos)
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SharedState) };
    if cmd as u8 == CMD_CAT_LOAD_SEL {
        let gidx = ((st.slice_start as usize) + (st.arg0 as usize)).min(ITEMS.len() - 1);
        let [p_or_a, km] = unsafe { *ITEMS.get_unchecked(gidx) };
        let kind = km >> 6;
        let meta = km & 0x3F;
        st.sel_kind = kind;
        st.sel_prop = p_or_a;
        st.sel_meta = if kind == KIND_ACTION { p_or_a } else { meta };
        if kind == KIND_NUM {
            let (lo, hi, step) = num_bounds_u8(p_or_a);
            st.sel_lo = lo;
            st.sel_hi = hi;
            st.sel_step = step;
        } else if kind == KIND_CHOICE {
            st.choice_prop = p_or_a;
            st.choice_meta = meta;
            st.sheet_tlen =
                copy_bytes(&mut st.sheet_title, 0, nth_packed_slice(LABELS, gidx as u8)) as u8;
        }
        return 0;
    }

    let start = st.slice_start;
    let count = st.slice_count;
    let sel = st.sel;
    let sy = st.cur_y;
    let anim = st.anim_tick;
    let sec = st.sec_status;
    let choice_cache = unsafe { core::slice::from_raw_parts(st.cache.raw.as_ptr(), 160) };

    let mut ch_ord = 0u8;
    let mut idx = 0u8;
    while idx < count {
        let gidx = ((start as usize) + (idx as usize)).min(ITEMS.len() - 1);
        let [p_or_a, km] = unsafe { *ITEMS.get_unchecked(gidx) };
        let kind = km >> 6;
        let meta = km & 0x3F;
        let y = ROW_START_Y + (idx as i16) * ROW_STEP_Y - sy;
        if y > -ROW_STEP_Y && y < 64 {
            let is_sel = idx == sel;
            let mut flags = u8::from(is_sel);
            let vstr: &[u8] = if kind == KIND_TOGGLE {
                flags |= FLAG_TOGGLE | if api.prop_get(p_or_a) != 0 { FLAG_TOGGLE_ON } else { 0 };
                b""
            } else if kind == KIND_NUM {
                let (a, b, _) = num_bounds_u8(p_or_a);
                let val = api.prop_get(p_or_a);
                if is_sel && st.editing != 0 {
                    flags |= FLAG_OUTLINE;
                    if val > a { flags |= FLAG_ARROW_LEFT; }
                    if val < b { flags |= FLAG_ARROW_RIGHT; }
                }
                fmt_num(val as u16, meta, &mut st.fmt_buf)
            } else if kind == KIND_CHOICE {
                nth_packed_slice(choice_cache, ch_ord)
            } else if p_or_a >= ACT_SEC_EXPOSE && p_or_a <= ACT_SEC_DIGITS {
                flags |= FLAG_TOGGLE
                    | if (sec & (1u32 << (p_or_a - ACT_SEC_PASSCODE))) != 0 { FLAG_TOGGLE_ON } else { 0 };
                b""
            } else {
                if is_sel && (p_or_a <= ACT_SUB_SYS_TWEAKS || (p_or_a >= ACT_SYS_STORAGE && p_or_a <= ACT_SYS_DFU)) {
                    flags |= FLAG_CHEVRON;
                }
                if p_or_a >= ACT_ASSET_SPLASH && p_or_a <= ACT_DEV_RADIO_ID {
                    cstr_slice(unsafe { st.str_fields.get_unchecked((p_or_a - ACT_ASSET_SPLASH) as usize) })
                } else if p_or_a == ACT_SEC_MAX_TRIES {
                    fmt_num(((sec >> 16) & 0xFF) as u16, UNIT_RAW, &mut st.fmt_buf)
                } else if p_or_a == ACT_SEC_PASSCODE {
                    if (sec & SEC_FLAG_IS_SET) != 0 { b"Set" } else { b"None" }
                } else {
                    b""
                }
            };
            draw_row(api, y, nth_packed_slice(LABELS, gidx as u8), vstr, (flags as u16) << 8, anim);
        }
        if kind == KIND_CHOICE {
            ch_ord += 1;
        }
        idx += 1;
    }
    0
}

krx_entry!(page_entry);
