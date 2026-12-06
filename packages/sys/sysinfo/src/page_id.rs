//! P1 v2 Block 2 (`PAGE_ID`): Live Runtime Telemetry (Uptime, Battery V/%, Current, Temp, Stack, Procs).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, krx_entry, prop};
use shared::*;

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SysInfoState) };
    let sy = st.cur_y;

    // ── Section: LIVE RUNTIME (y = 179..236) ────────────────────────────────
    let usb = api.prop_get(prop::USB_CONNECTED) != 0;
    sec_hdr(api, 179 - sy, b"RUNTIME", if usb { b"USB" } else { b"BAT" });

    let yu = 188 - sy;
    if yu >= 6 && yu <= 65 {
        let secs = udiv32(api, api.prop_get32(prop::TICKS_MS), 1000);
        let (mins, s) = udivmod32(api, secs, 60);
        let (h, m) = udivmod32(api, mins.min(5999), 60);
        let mut p = push_u16_dec(&mut st.fmt_buf, 0, h as u16, 2);
        set_byte(&mut st.fmt_buf, p, b':');
        p = push_u16_dec(&mut st.fmt_buf, p + 1, m as u16, 2);
        set_byte(&mut st.fmt_buf, p, b':');
        p = push_u16_dec(&mut st.fmt_buf, p + 1, s as u16, 2);
        kv_row(api, yu, b"Uptime", subslice(&st.fmt_buf, 0, p));
    }

    let yb = 196 - sy;
    if yb >= 6 && yb <= 65 {
        let mv = api.prop_get32(prop::BATT_MV) as u16;
        let vc = udiv32(api, mv as u32, 10) as u16;
        let pct = api.prop_get(prop::BATT_PCT) as u16;
        let mut p = kern_sdk::util::push_fixed2(&mut st.fmt_buf, 0, vc);
        p = copy_bytes(&mut st.fmt_buf, p, b"V  ");
        p = push_u16_dec(&mut st.fmt_buf, p, pct, 1);
        set_byte(&mut st.fmt_buf, p, b'%');
        kv_row(api, yb, b"Battery", subslice(&st.fmt_buf, 0, p + 1));
    }

    let yi = 204 - sy;
    if yi >= 6 && yi <= 65 {
        let ma = api.prop_get32(prop::BATT_MA) as u16;
        let mut p = push_u16_dec(&mut st.fmt_buf, 0, ma, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b" mA");
        if api.prop_get(prop::CHARGING) != 0 {
            p = copy_bytes(&mut st.fmt_buf, p, b" CHG");
        }
        kv_row(api, yi, b"Current", subslice(&st.fmt_buf, 0, p));
    }

    let yt = 212 - sy;
    if yt >= 6 && yt <= 65 {
        let raw = api.prop_get32(prop::MCU_TEMP) as i16;
        let (whole, frac) = udivmod32(api, raw.unsigned_abs() as u32, 10);
        let mut p = 0usize;
        if raw < 0 {
            set_byte(&mut st.fmt_buf, 0, b'-');
            p = 1;
        }
        p = push_u16_dec(&mut st.fmt_buf, p, whole as u16, 1);
        set_byte(&mut st.fmt_buf, p, b'.');
        p = push_u16_dec(&mut st.fmt_buf, p + 1, frac as u16, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b" C");
        kv_row(api, yt, b"Die Temp", subslice(&st.fmt_buf, 0, p));
    }

    let yst = 220 - sy;
    if yst >= 6 && yst <= 65 {
        let free = api.prop_get32(prop::STACK_FREE) as u16;
        let p = push_u16_dec(&mut st.fmt_buf, 0, free, 1);
        let p = copy_bytes(&mut st.fmt_buf, p, b" B");
        kv_row(api, yst, b"Stack Free", subslice(&st.fmt_buf, 0, p));
    }

    let ypr = 228 - sy;
    if ypr >= 6 && ypr <= 65 {
        let cnt = api.prop_get(prop::PROC_COUNT) as u16;
        let p = push_u16_dec(&mut st.fmt_buf, 0, cnt, 1);
        let p = copy_bytes(&mut st.fmt_buf, p, b" active");
        kv_row(api, ypr, b"Processes", subslice(&st.fmt_buf, 0, p));
    }

    0
}

krx_entry!(page_entry);
