//! P1 v2 Block 3 (`PAGE_STATS`): Deep Power Diagnostics Subview (Clean 2-Col Aligned Grid).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_TOMTHUMB, KrxApiTable, krx_entry};
use shared::*;

#[inline(never)]
fn kv_col(api: &KrxApiTable, x_l: i16, x_r: i16, y: i16, k: &[u8], v: &[u8]) {
    api.draw_text(x_l, y, k, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    api.draw_text(x_r, y, v, FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut PowerState) };

    // Clean vertical divider between Left [4..60] and Right [66..124] columns
    api.draw_line(63, 11, 63, 47, COLOR_FILL);

    // Row 1 (y = 16): Power (mW) | Drift (mV/m)
    let mw = udiv32(api, (st.v_mv as u32).saturating_mul(st.i_ma as u32), 1000) as u16;
    let n = push_u16_dec(&mut st.fmt_buf, 0, mw, 1);
    let n = copy_bytes(&mut st.fmt_buf, n, b"mW");
    kv_col(api, 4, 60, 16, b"PWR", subslice(&st.fmt_buf, 0, n));

    let d = push_signed_fixed1(&mut st.fmt_buf, 0, st.dv_dt_mv_min, true);
    let d = copy_bytes(&mut st.fmt_buf, d, b"mV");
    kv_col(api, 66, 124, 16, b"dV/m", subslice(&st.fmt_buf, 0, d));

    // Row 2 (y = 26): Die Temp | Ripple
    let t = push_signed_fixed1(&mut st.fmt_buf, 0, st.temp_dc, false);
    set_byte(&mut st.fmt_buf, t, b'C');
    kv_col(api, 4, 60, 26, b"TEMP", subslice(&st.fmt_buf, 0, t + 1));

    let r = push_u16_dec(&mut st.fmt_buf, 0, st.v_ripple_mv, 1);
    let r = copy_bytes(&mut st.fmt_buf, r, b"mV");
    kv_col(api, 66, 124, 26, b"RIPP", subslice(&st.fmt_buf, 0, r));

    // Row 3 (y = 36): Per-Cell (2S) | Est. Runtime (uses REAL configured st.cap_mah!)
    let cell_c = udiv32(api, st.v_mv as u32, 20) as u16;
    let c = push_fixed2(&mut st.fmt_buf, 0, cell_c);
    let c = copy_bytes(&mut st.fmt_buf, c, b"V");
    kv_col(api, 4, 60, 36, b"CELL", subslice(&st.fmt_buf, 0, c));

    if st.cap_mah > 0 {
        let rem_mah = udiv32(api, (st.cap_mah as u32) * (st.pct.min(100) as u32), 100);
        let hrs = udiv32(api, rem_mah, (st.i_ma as u32).max(15)).min(999) as u16;
        set_byte(&mut st.fmt_buf, 0, b'~');
        let m = push_u16_dec(&mut st.fmt_buf, 1, hrs, 1);
        set_byte(&mut st.fmt_buf, m, b'h');
        kv_col(api, 66, 124, 36, b"LIFE", subslice(&st.fmt_buf, 0, m + 1));
    } else {
        kv_col(api, 66, 124, 36, b"LIFE", b"EXT");
    }

    // Row 4 (y = 46): Raw ADC | Saved Voltage Offset
    let a = push_u16_dec(&mut st.fmt_buf, 0, st.adc_raw, 1);
    kv_col(api, 4, 60, 46, b"ADC", subslice(&st.fmt_buf, 0, a));

    let mag = if st.cal_tweak_mv < 0 {
        set_byte(&mut st.fmt_buf, 0, b'-');
        (-st.cal_tweak_mv) as u16
    } else {
        set_byte(&mut st.fmt_buf, 0, b'+');
        st.cal_tweak_mv as u16
    };
    let o = push_u16_dec(&mut st.fmt_buf, 1, mag, 1);
    let o = copy_bytes(&mut st.fmt_buf, o, b"mV");
    kv_col(api, 66, 124, 46, b"OFF", subslice(&st.fmt_buf, 0, o));

    // Footer: Session Min-Max in Volts + Log Snapshot badge
    let lo_c = udiv32(api, st.v_min.min(st.v_mv) as u32, 10) as u16;
    let hi_c = udiv32(api, st.v_max.max(st.v_mv) as u32, 10) as u16;
    let f = push_fixed2(&mut st.fmt_buf, 0, lo_c);
    set_byte(&mut st.fmt_buf, f, b'-');
    let f = push_fixed2(&mut st.fmt_buf, f + 1, hi_c);
    set_byte(&mut st.fmt_buf, f, b'V');
    api.draw_text(4, 61, subslice(&st.fmt_buf, 0, f + 1), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

    let l = copy_bytes(&mut st.fmt_buf, 0, b"Log #");
    let l = push_u16_dec(&mut st.fmt_buf, l, st.log_count as u16, 1);
    draw_key_badge_right(api, 126, 56, b"M", subslice(&st.fmt_buf, 0, l));
    0
}

krx_entry!(page_entry);
