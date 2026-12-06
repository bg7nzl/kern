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
    if st.graph_metric == 1 {
        i
    } else if st.graph_metric == 2 {
        udiv32(api, (v as u32).saturating_mul(i as u32), 1000) as u16
    } else {
        v
    }
}

#[inline(never)]
fn fmt_metric(api: &KrxApiTable, buf: &mut [u8; 28], mut p: usize, metric: u8, val: u16) -> usize {
    if metric == 0 {
        let vc = udiv32(api, val as u32, 10) as u16;
        p = push_fixed2(buf, p, vc);
        set_byte(buf, p, b'V');
        p + 1
    } else {
        p = push_u16_dec(buf, p, val, 1);
        copy_bytes(buf, p, if metric == 1 { b"mA" } else { b"mW" })
    }
}

#[inline(never)]
fn fmt_axis(api: &KrxApiTable, buf: &mut [u8; 28], metric: u8, val: u16) -> usize {
    if metric == 0 {
        let vc = udiv32(api, val as u32, 10) as u16;
        push_fixed2(buf, 0, vc)
    } else {
        push_u16_dec(buf, 0, val, 1)
    }
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut PowerState) };
    let m = st.graph_metric.min(2);
    let sp = st.graph_span.min(2);

    // Top-left: live value (e.g. "7.84V  16s")
    let cur = if m == 1 {
        st.i_ma
    } else if m == 2 {
        udiv32(api, (st.v_mv as u32).saturating_mul(st.i_ma as u32), 1000) as u16
    } else {
        st.v_mv
    };
    let mut n = fmt_metric(api, &mut st.fmt_buf, 0, m, cur);
    set_byte(&mut st.fmt_buf, n, b' ');
    n = copy_bytes(&mut st.fmt_buf, n + 1, nth_packed_slice(b"8s\016s\032s\0", sp));
    api.draw_text(4, 15, subslice(&st.fmt_buf, 0, n), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

    let mut avg = cur;
    let mut delta = 0u16;

    // Chart frame: x=24..124 (100 px), y=18..51 (33 px)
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

    let win = if sp == 0 { 16usize } else if sp == 1 { 32usize } else { RING_CAP };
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

        // Calm deadband centered around midpoint so flat voltage/current doesn't amplify 2mV ADC jitter
        let min_span: u16 = if m == 0 { 60 } else if m == 1 { 20 } else { 100 };
        let (plot_lo, plot_hi) = if delta < min_span {
            let mid = lo + (delta >> 1);
            let half = min_span >> 1;
            (mid.saturating_sub(half), mid.saturating_add(half))
        } else {
            let pad = (delta >> 3).max(4);
            (lo.saturating_sub(pad), hi.saturating_add(pad))
        };
        let span = (plot_hi.saturating_sub(plot_lo)).max(1) as u32;

        let n_hi = fmt_axis(api, &mut st.fmt_buf, m, plot_hi);
        api.draw_text(22, PY + 5, subslice(&st.fmt_buf, 0, n_hi), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
        let n_lo = fmt_axis(api, &mut st.fmt_buf, m, plot_lo);
        api.draw_text(22, PY + PH as i16 - 1, subslice(&st.fmt_buf, 0, n_lo), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

        let mut prev_x = 0i16;
        let mut prev_y = 0i16;
        let denom = (win - 1).max(1) as u32;
        let mut j = 0usize;
        while j < len {
            let idx = (st.ring_head as usize + RING_CAP - len + j) & (RING_CAP - 1);
            let v = sample_metric(api, st, idx);
            let x = PX + 2 + udiv32(api, (j as u32) * 95, denom) as i16;
            let rel = v.saturating_sub(plot_lo) as u32;
            let dy = udiv32(api, rel.saturating_mul(28), span).min(28) as i16;
            let y = (PY + PH as i16 - 3) - dy;
            if j > 0 {
                api.draw_line(prev_x, prev_y, x, y, COLOR_FILL);
            } else {
                api.fill_rect(x, y, 2, 2, COLOR_FILL);
            }
            prev_x = x;
            prev_y = y;
            j += 1;
        }
    }

    // Top-right: Avg + spread
    let mut b = copy_bytes(&mut st.fmt_buf, 0, b"Avg ");
    b = fmt_metric(api, &mut st.fmt_buf, b, m, avg);
    api.draw_text(124, 15, subslice(&st.fmt_buf, 0, b), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

    let next_span = nth_packed_slice(b"16s\032s\08s\0", sp);
    let next_metric = nth_packed_slice(b"Current\0Power\0Voltage\0", m);
    draw_key_badge(api, 2, 56, b"*", next_span);
    draw_key_badge_right(api, 126, 56, b"M", next_metric);
    0
}

krx_entry!(page_entry);
