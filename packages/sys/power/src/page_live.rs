//! P1 v2 Block 0 (`PAGE_LIVE`): Live Power Telemetry, SOC Bar & dV/dt Derivative.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable, krx_entry,
};
use shared::*;

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut PowerState) };

    // Hero Voltage + SOC %
    let v_c = udiv32(api, st.v_mv as u32, 10) as u16;
    let mut n = push_fixed2(&mut st.fmt_buf, 0, v_c);
    n = copy_bytes(&mut st.fmt_buf, n, b" V");
    api.draw_text(4, 18, subslice(&st.fmt_buf, 0, n), FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);

    let mut pn = push_u16_dec(&mut st.fmt_buf, 0, st.pct as u16, 1);
    pn = copy_bytes(&mut st.fmt_buf, pn, b"%");
    api.draw_text(124, 18, subslice(&st.fmt_buf, 0, pn), FONT_MUMATRIX, COLOR_FILL, ALIGN_RIGHT);

    // Wide SOC bar
    api.draw_progress_bar(4, 21, 120, 6, st.pct.min(100), true);

    // Row 1: Current (mA) & Power (mW)
    let mut c1 = push_u16_dec(&mut st.fmt_buf, 0, st.i_ma, 1);
    c1 = copy_bytes(&mut st.fmt_buf, c1, b"mA");
    draw_kv(api, 4, 36, b"LOAD", subslice(&st.fmt_buf, 0, c1));

    let mw = udiv32(api, (st.v_mv as u32).saturating_mul(st.i_ma as u32), 1000) as u16;
    let mut c2 = push_u16_dec(&mut st.fmt_buf, 0, mw, 1);
    c2 = copy_bytes(&mut st.fmt_buf, c2, b"mW");
    draw_kv(api, 68, 36, b"PWR", subslice(&st.fmt_buf, 0, c2));

    // Row 2: dV/dt derivative & MCU Temperature
    let mut d1 = push_signed_fixed1(&mut st.fmt_buf, 0, st.dv_dt_mv_min, true);
    d1 = copy_bytes(&mut st.fmt_buf, d1, b"mV");
    draw_kv(api, 4, 48, b"dV/m", subslice(&st.fmt_buf, 0, d1));

    let mut t1 = push_signed_fixed1(&mut st.fmt_buf, 0, st.temp_dc, false);
    t1 = copy_bytes(&mut st.fmt_buf, t1, b"C");
    draw_kv(api, 68, 48, b"TEMP", subslice(&st.fmt_buf, 0, t1));

    // Subtle raw ADC footer indicator
    let mut a1 = copy_bytes(&mut st.fmt_buf, 0, b"ADC ");
    a1 = push_u16_dec(&mut st.fmt_buf, a1, st.adc_raw, 1);
    api.draw_text(64, 17, subslice(&st.fmt_buf, 0, a1), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    0
}

krx_entry!(page_entry);
