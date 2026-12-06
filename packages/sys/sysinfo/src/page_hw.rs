//! P1 v2 Block 1 (`PAGE_HW`): Silicon Hardware IDs (MCU, BK4829, Flash JEDEC, Temp, Calib, Security).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    KRX_SYS_INFO_FLAG_CALIB_VALID, KRX_SYS_INFO_FLAG_HAS_CERT, KRX_SYS_INFO_FLAG_RDP_PROTECTED,
    KrxApiTable, krx_entry, prop,
};
use shared::*;

fn flash_vendor_label(jedec: u32) -> &'static [u8] {
    match (jedec >> 16) as u8 {
        0x85 => b"Puya ",
        0xEF => b"Winb ",
        0xC8 => b"Giga ",
        0x5E => b"Zbit ",
        0x20 => b"XTX ",
        _ => b"SPI ",
    }
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SysInfoState) };
    let sy = st.cur_y;

    // ── Section: HARDWARE (y = 112..190) ────────────────────────────────────
    let yhw = 112 - sy;
    if yhw >= 5 && yhw <= 66 {
        let mhz = udiv32(api, api.prop_get32(prop::CPU_HZ), 1_000_000) as u16;
        let p = push_u16_dec(&mut st.fmt_buf, 0, mhz, 1);
        let p = copy_bytes(&mut st.fmt_buf, p, b" MHz");
        sec_hdr(api, yhw, b"HARDWARE", subslice(&st.fmt_buf, 0, p));
    }

    kv_row(api, 123 - sy, b"MCU", cstr(&st.info.mcu));

    let ym = 133 - sy;
    if ym >= 6 && ym <= 65 {
        let mut p = push_u16_dec(&mut st.fmt_buf, 0, st.info.flash_kb, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b"K / ");
        p = push_u16_dec(&mut st.fmt_buf, p, st.info.sram_kb, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b"K");
        kv_row(api, ym, b"Flash / RAM", subslice(&st.fmt_buf, 0, p));
    }

    let yrf = 143 - sy;
    if yrf >= 6 && yrf <= 65 {
        let mut p = copy_bytes(&mut st.fmt_buf, 0, b"BK4829 0x");
        p = push_hex_u32(&mut st.fmt_buf, p, st.rf_chip_id & 0xFFFF, 4);
        kv_row(api, yrf, b"RF IC", subslice(&st.fmt_buf, 0, p));
    }

    let yfl = 153 - sy;
    if yfl >= 6 && yfl <= 65 {
        let j = st.jedec_id & 0x00FF_FFFF;
        let mut p = copy_bytes(&mut st.fmt_buf, 0, flash_vendor_label(j));
        p = copy_bytes(&mut st.fmt_buf, p, b"0x");
        p = push_hex_u32(&mut st.fmt_buf, p, j, 6);
        kv_row(api, yfl, b"NOR Flash", subslice(&st.fmt_buf, 0, p));
    }

    let yt = 163 - sy;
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

    let ycal = 173 - sy;
    if ycal >= 6 && ycal <= 65 {
        let mut p = if st.has_calib != 0 {
            set_byte(&mut st.fmt_buf, 0, if st.xtal_trim < 0 { b'-' } else { b'+' });
            push_u16_dec(&mut st.fmt_buf, 1, st.xtal_trim.unsigned_abs(), 1)
        } else {
            copy_bytes(&mut st.fmt_buf, 0, b"Default")
        };
        if (st.info.flags & KRX_SYS_INFO_FLAG_CALIB_VALID) != 0 {
            p = copy_bytes(&mut st.fmt_buf, p, b" (Valid)");
        }
        kv_row(api, ycal, b"XTAL Trim", subslice(&st.fmt_buf, 0, p));
    }

    let ys = 183 - sy;
    if ys >= 6 && ys <= 65 {
        let f = st.info.flags;
        let mut p = copy_bytes(
            &mut st.fmt_buf,
            0,
            if (f & KRX_SYS_INFO_FLAG_RDP_PROTECTED) != 0 { b"RDP / " } else { b"OPEN / " },
        );
        p = copy_bytes(
            &mut st.fmt_buf,
            p,
            if (f & KRX_SYS_INFO_FLAG_CALIB_VALID) != 0 { b"CAL / " } else { b"DEF / " },
        );
        p = copy_bytes(
            &mut st.fmt_buf,
            p,
            if (f & KRX_SYS_INFO_FLAG_HAS_CERT) != 0 { b"CERT" } else { b"NONE" },
        );
        kv_row(api, ys, b"Security", subslice(&st.fmt_buf, 0, p));
    }

    0
}

krx_entry!(page_entry);
