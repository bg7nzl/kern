//! P1 v2 Block 1 (`PAGE_BOTTOM`): Live Runtime Telemetry, Device Identity & Fixed Chrome.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_TOMTHUMB, KrxApiTable, krx_entry, prop,
};
use shared::*;

fn vis(y: i16) -> bool {
    y >= 10 && y <= 55
}

#[inline(never)]
fn kv_row(api: &KrxApiTable, y: i16, k: &[u8], v: &[u8]) {
    if vis(y) {
        api.draw_text(4, y, k, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        api.draw_text(120, y, v, FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    }
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SysInfoState) };
    let sy = st.cur_y;

    // ── Section 3: RUNTIME (Live Uptime, Stack Headroom, Active Tasks, USB) ─
    let yrt = 92 - sy;
    if yrt >= 8 && yrt <= 48 {
        let usb = api.prop_get(prop::USB_CONNECTED) != 0;
        draw_key_badge(api, 4, yrt, b"RUNTIME", if usb { b"USB" } else { b"" });
    }

    let yu = 107 - sy;
    if vis(yu) {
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

    let yst = 116 - sy;
    if vis(yst) {
        let free = api.prop_get32(prop::STACK_FREE) as u16;
        let p = push_u16_dec(&mut st.fmt_buf, 0, free, 1);
        let p = copy_bytes(&mut st.fmt_buf, p, b" B");
        kv_row(api, yst, b"Stack Free", subslice(&st.fmt_buf, 0, p));
    }

    let ypr = 125 - sy;
    if vis(ypr) {
        let cnt = api.prop_get(prop::PROC_COUNT) as u16;
        let p = push_u16_dec(&mut st.fmt_buf, 0, cnt, 1);
        let p = copy_bytes(&mut st.fmt_buf, p, b" active");
        kv_row(api, ypr, b"Processes", subslice(&st.fmt_buf, 0, p));
    }

    // ── Section 4: IDENTITY (Serial, MAC, MCU UID) ──────────────────────────
    let yid = 132 - sy;
    if yid >= 8 && yid <= 48 {
        draw_key_badge(api, 4, yid, b"IDENTITY", b"");
    }

    kv_row(api, 147 - sy, b"Serial", cstr(&st.info.serial));

    let ymac = 156 - sy;
    if vis(ymac) {
        let mut p = 0usize;
        let mut i = 0usize;
        while i < 6 {
            if i > 0 {
                set_byte(&mut st.fmt_buf, p, b':');
                p += 1;
            }
            p = push_hex2(&mut st.fmt_buf, p, byte_at(&st.info.mac, i));
            i += 1;
        }
        kv_row(api, ymac, b"MAC", subslice(&st.fmt_buf, 0, p));
    }

    let yuid = 165 - sy;
    if vis(yuid) {
        let mut p = 0usize;
        let mut i = 0usize;
        while i < 12 {
            p = push_hex2(&mut st.fmt_buf, p, byte_at(&st.info.mcu_uid, i));
            i += 1;
        }
        kv_row(api, yuid, b"UID", subslice(&st.fmt_buf, 0, p));
    }

    // Clear status bar band + fixed bottom action bar + proportional scrollbar
    api.fill_rect(0, 0, 128, 8, COLOR_CLEAR);
    api.fill_rect(0, 55, 128, 9, COLOR_CLEAR);
    draw_key_badge(api, 2, 56, b"*", b"Refresh");
    draw_key_badge_right(api, 126, 56, b"M", b"Actions");
    api.draw_scrollbar(124, 9, 44, st.cur_y.max(0) as u16, CONTENT_H as u16, VIEW_H as u16);
    0
}

krx_entry!(page_entry);
