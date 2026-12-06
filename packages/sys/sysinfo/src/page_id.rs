//! P1 v2 Block 2 (`PAGE_ID`): Live Runtime Telemetry & Unique Provisioning Identity (Serial, MAC, UID, QS-1).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_RIGHT, COLOR_FILL, FONT_TOMTHUMB, KRX_SYS_INFO_FLAG_HAS_CERT, KrxApiTable, krx_entry, prop,
};
use shared::*;

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SysInfoState) };
    let sy = st.cur_y;

    // ── Section 3: RUNTIME (y = 142..180) ───────────────────────────────────
    let yrt = 142 - sy;
    if yrt >= 4 && yrt <= 62 {
        let usb = api.prop_get(prop::USB_CONNECTED) != 0;
        draw_key_badge(api, 4, yrt, b"RUNTIME", if usb { b"USB" } else { b"" });
    }

    let yu = 157 - sy;
    if yu >= 8 && yu <= 63 {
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

    let yst = 166 - sy;
    if yst >= 8 && yst <= 63 {
        let free = api.prop_get32(prop::STACK_FREE) as u16;
        let cnt = api.prop_get(prop::PROC_COUNT) as u16;
        let mut p = push_u16_dec(&mut st.fmt_buf, 0, free, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b" B / ");
        p = push_u16_dec(&mut st.fmt_buf, p, cnt, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b" procs");
        kv_row(api, yst, b"Stack/CPU", subslice(&st.fmt_buf, 0, p));
    }

    // ── Section 4: IDENTITY & PROVISIONING (y = 175..224) ───────────────────
    let yid = 175 - sy;
    if yid >= 4 && yid <= 62 {
        draw_key_badge(api, 4, yid, b"IDENTITY", b"");
    }

    kv_row(api, 190 - sy, b"Serial", cstr(&st.info.serial));

    let ymac = 199 - sy;
    if ymac >= 8 && ymac <= 63 {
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

    let yuid = 208 - sy;
    if yuid >= 8 && yuid <= 63 {
        let mut p = 0usize;
        let mut i = 0usize;
        while i < 12 {
            p = push_hex2(&mut st.fmt_buf, p, byte_at(&st.info.mcu_uid, i));
            i += 1;
        }
        kv_row(api, yuid, b"UID", subslice(&st.fmt_buf, 0, p));
    }

    let yqs = 217 - sy;
    if yqs >= 8 && yqs <= 63 {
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

    0
}

krx_entry!(page_entry);
