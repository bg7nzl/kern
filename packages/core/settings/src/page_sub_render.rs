//! P1 v2 Block 10 (`PAGE_SUB_RENDER`): 28-Item Expert Tweaks & Submenu Renderer (`<= 2,048 B`).
//!
//! Renders Boot Splash, Display Tweaks, Audio Tweaks, Button Tweaks, Battery Tweaks,
//! Apps Runtime, and System Tweaks with full descriptive labels and zero string truncation.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, krx_entry, nth_packed_slice, prop};
use shared::*;

const UNIT_RAW: u8 = 0;
const UNIT_DB: u8 = 1;
const UNIT_MV: u8 = 2;
const UNIT_KB: u8 = 3;
const UNIT_MS: u8 = 4;
const UNIT_SMV: u8 = 5;

const fn tog(p: u8) -> [u8; 2] { [p, KIND_TOGGLE << 6] }
const fn num(p: u8, u: u8) -> [u8; 2] { [p, (KIND_NUM << 6) | u] }
const fn chc(p: u8, t: u8) -> [u8; 2] { [p, (KIND_CHOICE << 6) | t] }
const fn act(a: u8) -> [u8; 2] { [a, KIND_ACTION << 6] }

const SUB_ITEMS: [[u8; 2]; 30] = [
    // Submenu 0: Boot Splash (0..3)
    act(ACT_ASSET_SPLASH),
    chc(prop::BOOT_SPLASH_ANIM, CH_SPLASH_ANIM),
    chc(prop::BOOT_SPLASH_DURATION, CH_SPLASH_DUR),
    // Submenu 1: Display Tweaks (3..7)
    tog(prop::INVERT_PIXELS),
    chc(prop::SHADING_MODE, CH_SHADING),
    tog(prop::UI_ANIMATIONS),
    chc(prop::REFRESH_RATE, CH_REFRESH),
    // Submenu 2: Audio Tweaks (7..10)
    num(prop::MIC_GAIN, UNIT_DB),
    chc(prop::AUDIO_PROFILE, CH_AUDIO_PROF),
    act(ACT_AUDIO_VOICE_PROMPT),
    // Submenu 3: Button Tweaks (10..15)
    chc(prop::HOLD_DELAY, CH_HOLD_DELAY),
    chc(prop::REPEAT_RATE, CH_REPEAT),
    tog(prop::FAST_SCROLL),
    tog(prop::F_DRAWER),
    chc(prop::NAV_LAYOUT, CH_NAV_LAYOUT),
    // Submenu 4: Battery Tweaks (15..20)
    chc(prop::POWER_PROFILE, CH_PWR_PROF),
    tog(prop::CHARGE_DETECT),
    num(PROP_BATT_TWEAK, UNIT_SMV),
    num(PROP_BATT_WARN, UNIT_MV),
    num(PROP_BATT_SHUT, UNIT_MV),
    // Submenu 5: Apps Runtime (20..28)
    chc(prop::PAGER_POLICY, CH_PAGER),
    chc(prop::SWAP_POLICY, CH_SWAP),
    num(prop::ZONE_B_CACHE_KB, UNIT_KB),
    num(prop::MAX_STRIKES, UNIT_RAW),
    num(prop::DAEMON_BUDGET_MS, UNIT_MS),
    num(prop::HOOK_BUDGET_MS, UNIT_MS),
    tog(prop::SHOW_NUMBERS),
    tog(prop::SHOW_LABELS),
    // Submenu 6: System Tweaks (28..30)
    chc(prop::CPU_CLOCK, CH_CPU_CLK),
    chc(prop::UART_BAUD, CH_UART_BAUD),
];

const SUB_LABELS: &[u8] = b"\
Image\0Animation\0Duration\0\
Invert Pixels\0Shading Mode\0Animations\0Refresh Rate\0\
Mic Gain\0RX Profile\0Voice Prompt\0\
Hold Delay\0Repeat Rate\0Fast Scroll\0F-Key Drawer\0Nav Layout\0\
Power Profile\0Charge Detect\0Calib Tweak\0Low Warn\0Cutoff Volt\0\
Pager Policy\0Swap Policy\0Zone B Cache\0Max Strikes\0Daemon Budget\0Hook Budget\0Key Badges\0App Titles\0\
CPU Clock\0UART Baud\0";

const NUM_BOUNDS: [[u8; 4]; 5] = {
    let mut out = [[0u8; 4]; 5];
    let mut k = 0usize;
    let mut i = 0usize;
    while i < SUB_ITEMS.len() {
        let [pid, km] = SUB_ITEMS[i];
        if (km >> 6) == KIND_NUM && pid < PROP_BATT_TWEAK {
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
fn fmt_num<'a>(val: i16, unit: u8, buf: &'a mut [u8; 20]) -> &'a [u8] {
    let mut pos = 0usize;
    let mag: u16 = if val < 0 {
        set_byte(buf, 0, b'-');
        pos = 1;
        (-val) as u16
    } else {
        if unit == UNIT_SMV && val > 0 {
            set_byte(buf, 0, b'+');
            pos = 1;
        }
        val as u16
    };
    pos = push_u16_dec(buf, pos, mag, 0);
    let uid = if unit == UNIT_SMV { UNIT_MV } else { unit };
    pos = copy_bytes(buf, pos, nth_packed_slice(b"\0dB\0mV\0KB\0ms\0", uid));
    subslice(buf, 0, pos)
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SharedState) };
    if cmd as u8 == CMD_CAT_LOAD_SEL {
        let gidx = ((st.slice_start as usize) + (st.arg0 as usize)).min(SUB_ITEMS.len() - 1);
        let [p_or_a, km] = unsafe { *SUB_ITEMS.get_unchecked(gidx) };
        let kind = km >> 6;
        let meta = km & 0x3F;
        st.sel_kind = kind;
        st.sel_prop = p_or_a;
        st.sel_meta = if kind == KIND_ACTION { p_or_a } else { meta };
        if kind == KIND_NUM && p_or_a < PROP_BATT_TWEAK {
            let (lo, hi, step) = num_bounds_u8(p_or_a);
            st.sel_lo = lo;
            st.sel_hi = hi;
            st.sel_step = step;
        } else if kind == KIND_CHOICE {
            st.choice_prop = p_or_a;
            st.choice_meta = meta;
            st.sheet_tlen =
                copy_bytes(&mut st.sheet_title, 0, nth_packed_slice(SUB_LABELS, gidx as u8)) as u8;
        }
        return 0;
    }

    let start = st.slice_start;
    let count = st.slice_count;
    let sel = st.sel;
    let sy = st.cur_y;
    let anim = st.anim_tick;
    let choice_cache = unsafe { core::slice::from_raw_parts(st.cache.raw.as_ptr(), 160) };

    let mut ch_ord = 0u8;
    let mut idx = 0u8;
    while idx < count {
        let gidx = ((start as usize) + (idx as usize)).min(SUB_ITEMS.len() - 1);
        let [p_or_a, km] = unsafe { *SUB_ITEMS.get_unchecked(gidx) };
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
                let (val, lo, hi): (i16, i16, i16) = if p_or_a == PROP_BATT_TWEAK {
                    (st.batt_tweak_mv, -500, 500)
                } else if p_or_a == PROP_BATT_WARN {
                    (st.batt_warn_mv as i16, 6000, 7600)
                } else if p_or_a == PROP_BATT_SHUT {
                    (st.batt_shut_mv as i16, 5800, 7000)
                } else {
                    let (a, b, _) = num_bounds_u8(p_or_a);
                    (api.prop_get(p_or_a) as i16, a as i16, b as i16)
                };
                if is_sel && st.editing != 0 {
                    flags |= FLAG_OUTLINE;
                    if val > lo { flags |= FLAG_ARROW_LEFT; }
                    if val < hi { flags |= FLAG_ARROW_RIGHT; }
                }
                fmt_num(val, meta, &mut st.fmt_buf)
            } else if kind == KIND_CHOICE {
                nth_packed_slice(choice_cache, ch_ord)
            } else if p_or_a == ACT_AUDIO_VOICE_PROMPT {
                flags |= FLAG_TOGGLE | if st.voice_prompt != 0 { FLAG_TOGGLE_ON } else { 0 };
                b""
            } else if p_or_a == ACT_ASSET_SPLASH {
                cstr_slice(&st.str_fields[0])
            } else {
                b""
            };
            draw_row(api, y, nth_packed_slice(SUB_LABELS, gidx as u8), vstr, (flags as u16) << 8, anim);
        }
        if kind == KIND_CHOICE {
            ch_ord += 1;
        }
        idx += 1;
    }
    0
}

krx_entry!(page_entry);
