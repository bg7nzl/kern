//! P1 v2 Block 2 (`PAGE_ID`): Silicon Provisioning (QS-1, Split MCU UID) & Live Runtime Telemetry.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KRX_SYS_INFO_FLAG_HAS_CERT, KrxApiTable, krx_entry, prop};
use shared::*;

#[inline(never)]
fn draw_uid_half(api: &KrxApiTable, st: &mut SysInfoState, y: i16, label: &[u8], start: usize) {
    if y >= 6 && y <= 65 {
        let mut p = 0usize;
        let mut i = 0usize;
        while i < 6 {
            if i == 2 || i == 4 {
                set_byte(&mut st.fmt_buf, p, b'-');
                p += 1;
            }
            p = push_hex2(&mut st.fmt_buf, p, byte_at(&st.info.mcu_uid, start + i));
            i += 1;
        }
        kv_row(api, y, label, subslice(&st.fmt_buf, 0, p));
    }
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SysInfoState) };
    let sy = st.cur_y;

    // ── Section: PROVISIONING (y = 196..234) ────────────────────────────────
    sec_hdr(api, 196 - sy, b"PROVISIONING", b"");

    let yqs = 207 - sy;
    if yqs >= 6 && yqs <= 65 {
        let has_cert = (st.info.flags & KRX_SYS_INFO_FLAG_HAS_CERT) != 0;
        let qlen = (st.info.qs1_len as usize).min(17);
        let p = if !has_cert {
            copy_bytes(&mut st.fmt_buf, 0, b"(no cert)")
        } else if st.info.qs1_status == 1 || qlen == 0 {
            copy_bytes(&mut st.fmt_buf, 0, b"(invalid)")
        } else {
            let mut k = copy_bytes(&mut st.fmt_buf, 0, subslice(&st.info.qs1, 0, qlen));
            if st.info.qs1_status == 2 {
                k = copy_bytes(&mut st.fmt_buf, k, b" OK");
            }
            k
        };
        kv_row(api, yqs, b"QS-1", subslice(&st.fmt_buf, 0, p));
    }

    draw_uid_half(api, st, 217 - sy, b"UID High", 0);
    draw_uid_half(api, st, 227 - sy, b"UID Low", 6);

    // ── Section: RUNTIME (y = 240..278) ─────────────────────────────────────
    let usb = api.prop_get(prop::USB_CONNECTED) != 0;
    sec_hdr(api, 240 - sy, b"RUNTIME", if usb { b"USB" } else { b"" });

    let yu = 251 - sy;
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

    let yst = 261 - sy;
    if yst >= 6 && yst <= 65 {
        let free = api.prop_get32(prop::STACK_FREE) as u16;
        let p = push_u16_dec(&mut st.fmt_buf, 0, free, 1);
        let p = copy_bytes(&mut st.fmt_buf, p, b" B");
        kv_row(api, yst, b"Stack Free", subslice(&st.fmt_buf, 0, p));
    }

    let ypr = 271 - sy;
    if ypr >= 6 && ypr <= 65 {
        let cnt = api.prop_get(prop::PROC_COUNT) as u16;
        let p = push_u16_dec(&mut st.fmt_buf, 0, cnt, 1);
        let p = copy_bytes(&mut st.fmt_buf, p, b" active");
        kv_row(api, ypr, b"Processes", subslice(&st.fmt_buf, 0, p));
    }

    0
}

krx_entry!(page_entry);
