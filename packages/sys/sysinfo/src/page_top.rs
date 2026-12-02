//! P1 v2 Block 0 (`PAGE_TOP`): Hero System/Firmware Build & Hardware/Security Sections.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KRX_SYS_INFO_FLAG_CALIB_VALID,
    KRX_SYS_INFO_FLAG_HAS_CERT, KRX_SYS_INFO_FLAG_RDP_PROTECTED, KrxApiTable, krx_entry, prop,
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

    // ── Section 1: Hero Device Model & Firmware Build (y = 10..42) ──────────
    let y0 = 17 - sy;
    if vis(y0) {
        let model = cstr(&st.info.model);
        let title = if model.is_empty() { b"Kern Radio" } else { model };
        api.draw_text(4, y0, title, FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);

        let mut p = copy_bytes(&mut st.fmt_buf, 0, b"v");
        p = push_u16_dec(&mut st.fmt_buf, p, st.info.fw_major as u16, 1);
        set_byte(&mut st.fmt_buf, p, b'.');
        p = push_u16_dec(&mut st.fmt_buf, p + 1, st.info.fw_minor as u16, 1);
        set_byte(&mut st.fmt_buf, p, b'.');
        p = push_u16_dec(&mut st.fmt_buf, p + 1, st.info.fw_patch as u16, 1);
        api.draw_text(120, y0, subslice(&st.fmt_buf, 0, p), FONT_MUMATRIX, COLOR_FILL, ALIGN_RIGHT);
    }

    let y1 = 27 - sy;
    if vis(y1) {
        let mut p = copy_bytes(&mut st.fmt_buf, 0, cstr(&st.info.git_hash));
        let dt = cstr(&st.info.build_date);
        if !dt.is_empty() {
            set_byte(&mut st.fmt_buf, p, b' ');
            p = copy_bytes(&mut st.fmt_buf, p + 1, dt);
        }
        kv_row(api, y1, b"Build", subslice(&st.fmt_buf, 0, p));
    }

    let y2 = 36 - sy;
    if vis(y2) {
        let mut p = copy_bytes(&mut st.fmt_buf, 0, b"v");
        p = push_u16_dec(&mut st.fmt_buf, p, api.prop_get(prop::OS_VERSION) as u16, 1);
        let bv = cstr(&st.info.boot_ver);
        if !bv.is_empty() {
            p = copy_bytes(&mut st.fmt_buf, p, b" / BL ");
            p = copy_bytes(&mut st.fmt_buf, p, bv);
        }
        kv_row(api, y2, b"ABI", subslice(&st.fmt_buf, 0, p));
    }

    // ── Section 2: HARDWARE (MCU, Clock, Memory, Die Temp, Security) ────────
    let yhw = 43 - sy;
    if yhw >= 8 && yhw <= 48 {
        draw_key_badge(api, 4, yhw, b"HARDWARE", b"");
        let mhz = udiv32(api, api.prop_get32(prop::CPU_HZ), 1_000_000) as u16;
        let p = push_u16_dec(&mut st.fmt_buf, 0, mhz, 1);
        let p = copy_bytes(&mut st.fmt_buf, p, b" MHz");
        api.draw_text(120, yhw + 5, subslice(&st.fmt_buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    }

    kv_row(api, 58 - sy, b"MCU", cstr(&st.info.mcu));

    let ym = 67 - sy;
    if vis(ym) {
        let mut p = push_u16_dec(&mut st.fmt_buf, 0, st.info.flash_kb, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b"K / ");
        p = push_u16_dec(&mut st.fmt_buf, p, st.info.sram_kb, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b"K RAM");
        kv_row(api, ym, b"Memory", subslice(&st.fmt_buf, 0, p));
    }

    let yt = 76 - sy;
    if vis(yt) {
        let raw = api.prop_get32(prop::MCU_TEMP) as i16;
        let neg = raw < 0;
        let abs = if neg { (-raw) as u32 } else { raw as u32 };
        let (whole, frac) = udivmod32(api, abs, 10);
        let mut p = 0usize;
        if neg {
            set_byte(&mut st.fmt_buf, 0, b'-');
            p = 1;
        }
        p = push_u16_dec(&mut st.fmt_buf, p, whole as u16, 1);
        set_byte(&mut st.fmt_buf, p, b'.');
        p = push_u16_dec(&mut st.fmt_buf, p + 1, frac as u16, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b" C");
        kv_row(api, yt, b"Die Temp", subslice(&st.fmt_buf, 0, p));
    }

    let ys = 85 - sy;
    if vis(ys) {
        let f = st.info.flags;
        let mut p = copy_bytes(&mut st.fmt_buf, 0, if (f & KRX_SYS_INFO_FLAG_RDP_PROTECTED) != 0 { b"RDP " } else { b"OPEN " });
        p = copy_bytes(&mut st.fmt_buf, p, if (f & KRX_SYS_INFO_FLAG_CALIB_VALID) != 0 { b"CAL " } else { b"DEF " });
        p = copy_bytes(&mut st.fmt_buf, p, if (f & KRX_SYS_INFO_FLAG_HAS_CERT) != 0 { b"CERT" } else { b"NOCERT" });
        kv_row(api, ys, b"Status", subslice(&st.fmt_buf, 0, p));
    }

    0
}

krx_entry!(page_entry);
