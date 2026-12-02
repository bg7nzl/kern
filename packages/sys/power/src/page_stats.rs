//! P1 v2 Block 3 (`PAGE_STATS`): Deep Power Diagnostics Subview.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_TOMTHUMB, KrxApiTable, krx_entry};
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

    // Row 3: Raw ADC & Session mAh (mah_uamp_s / 7200)
    let a = push_u16_dec(&mut st.fmt_buf, 0, st.adc_raw, 1);
    draw_kv(api, 4, 42, b"ADC", subslice(&st.fmt_buf, 0, a));

    let mah = udiv32(api, st.mah_uamp_s, 7200) as u16;
    let mut m = push_u16_dec(&mut st.fmt_buf, 0, mah, 1);
    m = copy_bytes(&mut st.fmt_buf, m, b"mAh");
    draw_kv(api, 68, 42, b"USED", subslice(&st.fmt_buf, 0, m));

    // Footer: Session Min-Max + Log snapshot hint
    api.fill_rect(4, 49, 120, 1, COLOR_FILL);
    let mut f = push_u16_dec(&mut st.fmt_buf, 0, st.v_min.min(st.v_mv), 1);
    f = copy_bytes(&mut st.fmt_buf, f, b"-");
    f = push_u16_dec(&mut st.fmt_buf, f, st.v_max, 1);
    f = copy_bytes(&mut st.fmt_buf, f, b"mV");
    api.draw_text(4, 60, subslice(&st.fmt_buf, 0, f), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

    let mut l = copy_bytes(&mut st.fmt_buf, 0, b"[MENU] Log #");
    l = push_u16_dec(&mut st.fmt_buf, l, st.log_count as u16, 1);
    api.draw_text(124, 60, subslice(&st.fmt_buf, 0, l), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    0
}

krx_entry!(page_entry);
