//! P1 v2 Block 0 (`PAGE_CAT_RENDER`): 66-Item Compact 2-Byte Schema & Pure-RAM Renderer (`<= 2,048 B`).
//!
//! Each item packs `(prop_or_act, (kind << 6) | meta)` into 2 bytes (`132 B` total) with `label_idx == i`.
//! Choice strings live in `st.cache.raw[0..160]` (hydrated once on entry by `PAGE_CHOICES`).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, SEC_FLAG_IS_SET, krx_entry, nth_packed_slice, prop};
use shared::*;

const UNIT_RAW: u8 = 0;
const UNIT_PCT: u8 = 1;
const UNIT_DB: u8 = 2;
const UNIT_MV: u8 = 3;
const UNIT_KB: u8 = 4;
const UNIT_MS: u8 = 5;

const fn tog(p: u8) -> [u8; 2] { [p, KIND_TOGGLE << 6] }
const fn num(p: u8, u: u8) -> [u8; 2] { [p, (KIND_NUM << 6) | u] }
const fn chc(p: u8, t: u8) -> [u8; 2] { [p, (KIND_CHOICE << 6) | t] }
const fn act(a: u8) -> [u8; 2] { [a, KIND_ACTION << 6] }

const ITEMS: [[u8; 2]; 66] = [
    // Display (0..8)
    chc(prop::BACKLIGHT_TIME, CH_BL_TIME),
    num(prop::BACKLIGHT_MAX, UNIT_RAW),
    num(prop::BACKLIGHT_MIN, UNIT_RAW),
    num(prop::CONTRAST, UNIT_PCT),
    tog(prop::INVERT_PIXELS),
    chc(prop::SHADING_MODE, CH_SHADING),
    tog(prop::UI_ANIMATIONS),
    chc(prop::REFRESH_RATE, CH_REFRESH),
    // Audio (8..15)
    num(prop::VOLUME, UNIT_RAW),
    num(prop::BEEP_GAIN, UNIT_RAW),
    chc(prop::KEY_BEEP, CH_KEY_BEEP),
    num(prop::MIC_GAIN, UNIT_DB),
    act(ACT_ASSET_ROGER),
    act(ACT_ASSET_JINGLE),
    chc(prop::AUDIO_PROFILE, CH_AUDIO_PROF),
    // Buttons (15..21)
    act(ACT_SHORTCUTS),
    chc(prop::PTT_MODE, CH_PTT_MODE),
    chc(prop::AUTO_LOCK, CH_AUTO_LOCK),
    chc(prop::F_KEY_TIMEOUT, CH_F_TIMEOUT),
    tog(prop::FAST_SCROLL),
    act(ACT_SUB_BTN_TWEAKS),
    // Battery (21..26)
    chc(prop::BATTERY_TYPE, CH_BATT_K1),
    chc(prop::BATTERY_FORMAT, CH_BATT_FMT),
    chc(prop::AUTO_POWER_OFF, CH_AUTO_OFF),
    act(ACT_SUB_BATT_INFO),
    act(ACT_SUB_BATT_TWEAKS),
    // Device (26..32)
    act(ACT_DEV_MODEL),
    act(ACT_DEV_OWNER),
    act(ACT_DEV_TAG),
    act(ACT_DEV_RADIO_ID),
    act(ACT_BANDPLANS),
    act(ACT_SUB_SPLASH),
    // Apps (32..38)
    act(ACT_INSTALLED_APPS),
    chc(prop::LAUNCHER_STYLE, CH_LAUNCHER),
    tog(prop::SHOW_NUMBERS),
    tog(prop::SHOW_LABELS),
    chc(prop::STARTUP_APP, CH_STARTUP),
    act(ACT_SUB_RUNTIME),
    // System (38..47)
    act(ACT_SYS_INFO),
    act(ACT_SYS_STORAGE),
    act(ACT_SYS_CALIB),
    act(ACT_SYS_MODULES),
    act(ACT_SYS_DFU),
    chc(prop::CPU_CLOCK, CH_CPU_CLK),
    chc(prop::UART_BAUD, CH_UART_BAUD),
    act(ACT_RESET_SETTINGS),
    act(ACT_REBOOT_RADIO),
    // Security (47..52)
    act(ACT_SEC_PASSCODE),
    act(ACT_SEC_EXPOSE),
    act(ACT_SEC_DIGITS),
    act(ACT_SEC_STEALTH),
    act(ACT_SEC_MAX_TRIES),
    // Submenu: Boot Splash (52..55)
    act(ACT_ASSET_SPLASH),
    chc(prop::BOOT_SPLASH_ANIM, CH_SPLASH_ANIM),
    chc(prop::BOOT_SPLASH_DURATION, CH_SPLASH_DUR),
    // Submenu: Button Tweaks (55..57)
    chc(prop::HOLD_DELAY, CH_HOLD_DELAY),
    chc(prop::REPEAT_RATE, CH_REPEAT),
    // Submenu: Battery Tweaks (57..60)
    num(PROP_BATT_TWEAK, UNIT_MV),
    tog(prop::CHARGE_DETECT),
    chc(prop::POWER_PROFILE, CH_PWR_PROF),
    // Submenu: Apps Runtime (60..66)
    chc(prop::PAGER_POLICY, CH_PAGER),
    chc(prop::SWAP_POLICY, CH_SWAP),
    num(prop::ZONE_B_CACHE_KB, UNIT_KB),
    num(prop::MAX_STRIKES, UNIT_RAW),
    num(prop::DAEMON_BUDGET_MS, UNIT_MS),
    num(prop::HOOK_BUDGET_MS, UNIT_MS),
];

const LABELS: &[u8] = b"\
Backlight Time\0Max Brightness\0Min Brightness\0Contrast\0Invert Pixels\0Shading Mode\0Animations\0Refresh Rate\0\
AF Gain\0Beep Volume\0Key Beep\0Mic Gain\0Roger Beep\0Boot Jingle\0RX Profile\0\
Shortcuts\0PTT Mode\0Auto Lock\0Sticky F-Key\0Fast Scroll\0Tweaks\0\
Capacity\0Status Bar\0Deep Sleep\0Battery Info\0Tweaks\0\
Model\0Owner\0Tag\0Radio ID\0Bandplans\0Boot Splash\0\
Packages\0Launcher Style\0Key Badges\0App Titles\0Startup App\0Runtime\0\
System Info\0Storage\0Calibration\0Services\0DFU Update\0CPU Clock\0UART Baud\0Reset Settings\0Restart Radio\0\
Passcode\0Show Length\0Only Digits\0Dimmed\0Max Tries\0\
Image\0Animation\0Duration\0\
Hold Delay\0Repeat Rate\0\
Calib Tweak\0Charge Detect\0Power Profile\0\
Pager Policy\0Swap Policy\0Zone B Cache\0Max Strikes\0Daemon Budget\0Hook Budget\0";

const NUM_BOUNDS: [[u8; 4]; 10] = {
    let mut out = [[0u8; 4]; 10];
    let mut k = 0usize;
    let mut i = 0usize;
    while i < ITEMS.len() {
        let [pid, km] = ITEMS[i];
        if (km >> 6) == KIND_NUM && pid != PROP_BATT_TWEAK {
            let Some((min, max, step)) = prop::lookup_bounds(pid) else {
                panic!("missing Num prop bounds");
            };
            out[k] = [pid, min, max, step];
            k += 1;
        }
        i += 1;
    }
    assert!(k == 10);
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
        if unit == UNIT_MV && val > 0 {
            set_byte(buf, 0, b'+');
            pos = 1;
        }
        val as u16
    };
    pos = push_u16_dec(buf, pos, mag, 0);
    pos = copy_bytes(buf, pos, nth_packed_slice(b"\0%\0dB\0mV\0KB\0ms\0", unit));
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
        if kind == KIND_NUM && p_or_a != PROP_BATT_TWEAK {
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
                let (val, lo, hi): (i16, i16, i16) = if p_or_a == PROP_BATT_TWEAK {
                    (st.batt_tweak_mv, -500, 500)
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
            } else if p_or_a >= ACT_SEC_EXPOSE && p_or_a <= ACT_SEC_DIGITS {
                flags |= FLAG_TOGGLE
                    | if (sec & (1u32 << (p_or_a - ACT_SEC_PASSCODE))) != 0 { FLAG_TOGGLE_ON } else { 0 };
                b""
            } else {
                if is_sel && (p_or_a <= ACT_SUB_RUNTIME || p_or_a >= ACT_SYS_STORAGE) {
                    flags |= FLAG_CHEVRON;
                }
                if p_or_a >= ACT_ASSET_SPLASH && p_or_a <= ACT_DEV_RADIO_ID {
                    cstr_slice(unsafe { st.str_fields.get_unchecked((p_or_a - ACT_ASSET_SPLASH) as usize) })
                } else if p_or_a == ACT_SEC_MAX_TRIES {
                    fmt_num(((sec >> 16) & 0xFF) as i16, UNIT_RAW, &mut st.fmt_buf)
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
