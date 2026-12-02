//! P1 v2 Block 1 (`PAGE_GRAPH`): Full-Screen Zoomable Voltage / Current / Power Chart.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_TOMTHUMB, KrxApiTable, krx_entry, nth_packed_slice,
};
use shared::*;

#[inline(always)]
fn sample_metric(api: &KrxApiTable, st: &PowerState, idx: usize) -> u16 {
    let v = unsafe { *st.v_ring.get_unchecked(idx) };
    let i = unsafe { *st.i_ring.get_unchecked(idx) };
    match st.graph_metric {
        1 => i,
        2 => udiv32(api, (v as u32).saturating_mul(i as u32), 1000) as u16,
        _ => v,
    }
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut PowerState) };

    // Top metric + live value + Avg/Delta
    let mname = nth_packed_slice(b"Voltage\0Current\0Power\0", st.graph_metric.min(2));
    let unit = nth_packed_slice(b"mV\0mA\0mW\0", st.graph_metric.min(2));
    let cur = match st.graph_metric {
        1 => st.i_ma,
        2 => udiv32(api, (st.v_mv as u32).saturating_mul(st.i_ma as u32), 1000) as u16,
        _ => st.v_mv,
    };
    let mut n = copy_bytes(&mut st.fmt_buf, 0, mname);
    n = copy_bytes(&mut st.fmt_buf, n, b" ");
    n = push_u16_dec(&mut st.fmt_buf, n, cur, 1);
    n = copy_bytes(&mut st.fmt_buf, n, unit);
    api.draw_text(4, 15, subslice(&st.fmt_buf, 0, n), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

    let mut avg = cur;
    let mut delta = 0u16;

    // Full-width crisp chart frame: x=24..124 (100 px), y=18..51 (33 px)
    const PX: i16 = 24;
    const PY: i16 = 18;
    const PW: u8 = 100;
    const PH: u8 = 33;
    api.draw_rect(PX, PY, PW, PH, COLOR_FILL);

    // Dotted horizontal midline
    let mut gx = PX + 2;
    while gx < PX + PW as i16 - 2 {
        api.fill_rect(gx, PY + (PH as i16 >> 1), 1, 1, COLOR_FILL);
        gx += 4;
    }

    let win = match st.graph_span {
        0 => 16usize,
        1 => 32usize,
        _ => RING_CAP,
    };
    let len = (st.ring_len as usize).min(win);
    if len > 0 {
        let mut lo = 0xFFFFu16;
        let mut hi = 0u16;
        let mut sum = 0u32;
        let mut i = 0usize;
        while i < len {
            let idx = (st.ring_head as usize + RING_CAP - len + i) & (RING_CAP - 1);
            let v = sample_metric(api, st, idx);
            if v < lo { lo = v; }
            if v > hi { hi = v; }
            sum = sum.saturating_add(v as u32);
            i += 1;
        }
        avg = udiv32(api, sum, len as u32) as u16;
        delta = hi.saturating_sub(lo);
        let plot_hi = if hi <= lo + 8 { lo.saturating_add(16) } else { hi };
        let span = (plot_hi - lo) as u32;

        let n_hi = push_u16_dec(&mut st.fmt_buf, 0, plot_hi, 1);
        api.draw_text(22, PY + 5, subslice(&st.fmt_buf, 0, n_hi), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
        let n_lo = push_u16_dec(&mut st.fmt_buf, 0, lo, 1);
        api.draw_text(22, PY + PH as i16 - 1, subslice(&st.fmt_buf, 0, n_lo), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

        let mut prev_x = 0i16;
        let mut prev_y = 0i16;
        let denom = (win - 1).max(1) as u32;
        let mut j = 0usize;
        while j < len {
            let idx = (st.ring_head as usize + RING_CAP - len + j) & (RING_CAP - 1);
            let v = sample_metric(api, st, idx);
            let x = PX + 2 + udiv32(api, (j as u32) * 95, denom) as i16;
            let rel = v.saturating_sub(lo) as u32;
            let dy = udiv32(api, rel.saturating_mul(28), span).min(28) as i16;
            let y = (PY + PH as i16 - 3) - dy;
            if j > 0 {
                api.draw_line(prev_x, prev_y, x, y, COLOR_FILL);
            }
            prev_x = x;
            prev_y = y;
            j += 1;
        }
    }

    // Top-right Avg/Delta summary
    let mut b = copy_bytes(&mut st.fmt_buf, 0, b"A:");
    b = push_u16_dec(&mut st.fmt_buf, b, avg, 1);
    b = copy_bytes(&mut st.fmt_buf, b, b" d:");
    b = push_u16_dec(&mut st.fmt_buf, b, delta, 1);
    api.draw_text(124, 15, subslice(&st.fmt_buf, 0, b), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

    // Bottom standard Kern keycap badges showing NEXT value (instant clarity!)
    let next_span = nth_packed_slice(b"32s\064s\016s\0", st.graph_span.min(2));
    let next_metric = nth_packed_slice(b"Current\0Power\0Voltage\0", st.graph_metric.min(2));
    draw_key_badge(api, 2, 56, b"*", next_span);
    draw_key_badge_right(api, 126, 56, b"M", next_metric);
    0
}

krx_entry!(page_entry);
