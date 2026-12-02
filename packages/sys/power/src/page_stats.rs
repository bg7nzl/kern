//! P1 v2 Block 3 (`PAGE_STATS`): Deep Power Diagnostics Subview.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{ALIGN_LEFT, COLOR_FILL, FONT_TOMTHUMB, KrxApiTable, krx_entry};
use shared::*;

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut PowerState) };

    // Row 1: Power (mW) & dV/dt (mV/min)
    let mw = udiv32(api, (st.v_mv as u32).saturating_mul(st.i_ma as u32), 1000) as u16;
    let mut n = push_u16_dec(&mut st.fmt_buf, 0, mw, 1);
    n = copy_bytes(&mut st.fmt_buf, n, b"mW");
    draw_kv(api, 4, 18, b"PWR", subslice(&st.fmt_buf, 0, n));

    let mut d = push_signed_fixed1(&mut st.fmt_buf, 0, st.dv_dt_mv_min, true);
    d = copy_bytes(&mut st.fmt_buf, d, b"mV");
    draw_kv(api, 68, 18, b"dV/m", subslice(&st.fmt_buf, 0, d));

    // Row 2: Temperature & Ripple
    let mut t = push_signed_fixed1(&mut st.fmt_buf, 0, st.temp_dc, false);
    t = copy_bytes(&mut st.fmt_buf, t, b"C");
    draw_kv(api, 4, 30, b"TEMP", subslice(&st.fmt_buf, 0, t));

    let mut r = push_u16_dec(&mut st.fmt_buf, 0, st.v_ripple_mv, 1);
    r = copy_bytes(&mut st.fmt_buf, r, b"mV");
    draw_kv(api, 68, 30, b"RIPP", subslice(&st.fmt_buf, 0, r));

    // Row 3: Per-Cell Voltage (2S) & Est. Runtime (assuming 2200 mAh pack)
    let cell_c = udiv32(api, st.v_mv as u32, 20) as u16;
    let mut c = push_fixed2(&mut st.fmt_buf, 0, cell_c);
    c = copy_bytes(&mut st.fmt_buf, c, b"V/c");
    draw_kv(api, 4, 42, b"CELL", subslice(&st.fmt_buf, 0, c));

    let rem_mah = (st.pct as u32).saturating_mul(22);
    let hrs = if st.i_ma > 0 { udiv32(api, rem_mah, st.i_ma as u32).min(999) as u16 } else { 0 };
    let mut m = copy_bytes(&mut st.fmt_buf, 0, b"~");
    m = push_u16_dec(&mut st.fmt_buf, m, hrs, 1);
    m = copy_bytes(&mut st.fmt_buf, m, b"h");
    draw_kv(api, 68, 42, b"EST", subslice(&st.fmt_buf, 0, m));

    // Footer: Session Min-Max + standard Kern UI key badge (zero separator line, zero "[MENU]" text!)
    let mut f = push_u16_dec(&mut st.fmt_buf, 0, st.v_min.min(st.v_mv), 1);
    f = copy_bytes(&mut st.fmt_buf, f, b"-");
    f = push_u16_dec(&mut st.fmt_buf, f, st.v_max, 1);
    f = copy_bytes(&mut st.fmt_buf, f, b"mV");
    api.draw_text(4, 61, subslice(&st.fmt_buf, 0, f), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

    let mut l = copy_bytes(&mut st.fmt_buf, 0, b"Log #");
    l = push_u16_dec(&mut st.fmt_buf, l, st.log_count as u16, 1);
    draw_key_badge_right(api, 126, 56, b"M", subslice(&st.fmt_buf, 0, l));
    0
}

krx_entry!(page_entry);
