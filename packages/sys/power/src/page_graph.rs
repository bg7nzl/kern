//! P1 v2 Block 1 (`PAGE_GRAPH`): Auto-Scaled Live Voltage / Current Sparkline Plot.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_TOMTHUMB, KrxApiTable, krx_entry,
};
use shared::*;

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut PowerState) };
    let is_curr = st.graph_mode != 0;

    // Header: mode + live value + hint
    let hdr = if is_curr { b"Current (mA)" as &[u8] } else { b"Voltage (mV)" };
    api.draw_text(3, 14, hdr, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    let cur_v = if is_curr { st.i_ma } else { st.v_mv };
    let mut n = push_u16_dec(&mut st.fmt_buf, 0, cur_v, 1);
    n = copy_bytes(&mut st.fmt_buf, n, if is_curr { b"mA [M]" } else { b"mV [M]" });
    api.draw_text(125, 14, subslice(&st.fmt_buf, 0, n), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

    // Plot frame: x=24..125 (101 px), y=17..50 (33 px)
    const PX: i16 = 24;
    const PY: i16 = 17;
    const PW: u8 = 101;
    const PH: u8 = 33;
    api.draw_rect(PX, PY, PW, PH, COLOR_FILL);

    let len = (st.ring_len as usize).min(RING_CAP);
    if len == 0 {
        return 0;
    }

    // Compute auto-scaled min/max across ring
    let mut lo = 0xFFFFu16;
    let mut hi = 0u16;
    let mut i = 0usize;
    while i < len {
        let idx = (st.ring_head as usize + RING_CAP - len + i) & (RING_CAP - 1);
        let v = if is_curr {
            unsafe { *st.i_ring.get_unchecked(idx) }
        } else {
            unsafe { *st.v_ring.get_unchecked(idx) }
        };
        if v < lo {
            lo = v;
        }
        if v > hi {
            hi = v;
        }
        i += 1;
    }
    if hi <= lo + 10 {
        hi = lo.saturating_add(20);
    }
    let span = (hi - lo) as u32;

    // Y-axis min/max labels
    let n_hi = push_u16_dec(&mut st.fmt_buf, 0, hi, 1);
    api.draw_text(22, PY + 5, subslice(&st.fmt_buf, 0, n_hi), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    let n_lo = push_u16_dec(&mut st.fmt_buf, 0, lo, 1);
    api.draw_text(22, PY + PH as i16 - 1, subslice(&st.fmt_buf, 0, n_lo), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

    // Draw polyline sparkline
    let mut prev_x = 0i16;
    let mut prev_y = 0i16;
    let mut j = 0usize;
    while j < len {
        let idx = (st.ring_head as usize + RING_CAP - len + j) & (RING_CAP - 1);
        let v = if is_curr {
            unsafe { *st.i_ring.get_unchecked(idx) }
        } else {
            unsafe { *st.v_ring.get_unchecked(idx) }
        };
        let x = PX + 2 + udiv32(api, (j as u32) * 96, (RING_CAP - 1) as u32) as i16;
        let rel = (v.saturating_sub(lo)) as u32;
        let dy = udiv32(api, rel.saturating_mul(28), span).min(28) as i16;
        let y = (PY + PH as i16 - 3) - dy;
        if j > 0 {
            api.draw_line(prev_x, prev_y, x, y, COLOR_FILL);
        }
        prev_x = x;
        prev_y = y;
        j += 1;
    }
    0
}

krx_entry!(page_entry);
