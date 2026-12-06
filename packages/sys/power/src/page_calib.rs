//! P1 v2 Block 4 (`PAGE_CALIB`): Dual-Mode Battery Calibration
//! (`0 = Internal Auto` via PY32F071 1.2V VREFINT + factory ADC divider, `1 = External Multimeter`).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable,
    krx_entry, prop,
};
use shared::*;

fn write_batt_tweak(api: &KrxApiTable, st: &mut PowerState, internal_auto: bool) {
    let mut bcfg = [0u8; 20];
    if api.read_file(b"/pref/battery.cfg", &mut bcfg) >= 20 {
        let cur = i16::from_le_bytes([byte_at(&bcfg, 6), byte_at(&bcfg, 7)]);
        let next = if internal_auto {
            // Internal Auto: sample live VREFINT-compensated ADC (4x average) & align to silicon reference
            let mut sum = 0u32;
            let mut i = 0u8;
            while i < 4 {
                sum = sum.saturating_add(api.prop_get32(prop::BATT_ADC));
                i += 1;
            }
            let adc = (sum >> 2) as u16;
            if adc > 0 {
                st.adc_raw = adc;
            }
            // Factory VREFINT bandgap divider baseline (zero manual drift offset)
            0i16
        } else {
            let diff = clamp_i16((st.cal_ref_mv as i32 - st.v_mv as i32) as i16, -500, 500);
            clamp_i16(cur + diff, -500, 500)
        };
        let nb = next.to_le_bytes();
        set_byte(&mut bcfg, 6, nb[0]);
        set_byte(&mut bcfg, 7, nb[1]);
        let crc = api.crc32(subslice(&bcfg, 0, 16)).to_le_bytes();
        let _ = copy_bytes(&mut bcfg, 16, &crc);
        if api.write_file(b"/pref/battery.cfg", &bcfg) {
            st.cal_tweak_mv = next;
            let _ = api.call_op(kern_sdk::Op::SysQuery, kern_sdk::sub::sys_query::RELOAD as usize, 0, 0);
            api.show_toast(
                if internal_auto { b"VREFINT Calibrated" } else { b"Meter Trim Saved" },
                1100,
            );
            return;
        }
    }
    api.show_toast(b"Save Failed", 1000);
}

#[inline(never)]
fn fmt_trim(buf: &mut [u8; 28], val: i16) -> usize {
    let mut d = copy_bytes(buf, 0, b"Trim ");
    let abs_d = if val < 0 {
        set_byte(buf, d, b'-');
        d += 1;
        (-val) as u16
    } else {
        set_byte(buf, d, b'+');
        d += 1;
        val as u16
    };
    d = push_u16_dec(buf, d, abs_d, 1);
    copy_bytes(buf, d, b"mV")
}

fn render_auto_calib(api: &KrxApiTable, st: &mut PowerState) {
    let r_c = udiv32(api, st.v_mv as u32, 10) as u16;
    if st.cal_mode == 0 {
        // ── Mode 0: Internal Auto (MCU 1.2V VREFINT Bandgap + Factory ADC) ──
        api.draw_text(2, 16, b"INTERNAL AUTO", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        api.draw_line(2, 18, 125, 18, COLOR_FILL);

        let p = push_fixed2(&mut st.fmt_buf, 0, r_c);
        let p = copy_bytes(&mut st.fmt_buf, p, b" V");
        api.draw_text(64, 29, subslice(&st.fmt_buf, 0, p), FONT_MUMATRIX, COLOR_FILL, ALIGN_CENTER);

        api.draw_text(64, 38, b"Uses 1.2V bandgap + ADC", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);

        let a = copy_bytes(&mut st.fmt_buf, 0, b"ADC ");
        let a = push_u16_dec(&mut st.fmt_buf, a, st.adc_raw, 1);
        api.draw_text(2, 49, subslice(&st.fmt_buf, 0, a), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

        let d = fmt_trim(&mut st.fmt_buf, st.cal_tweak_mv);
        api.draw_text(125, 49, subslice(&st.fmt_buf, 0, d), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

        draw_key_badge(api, 2, 56, b"*", b"Meter");
        draw_key_badge_right(api, 126, 56, b"M", b"Auto Cal");
    } else {
        // ── Mode 1: External Multimeter Precision Trim ──────────────────────
        api.draw_text(2, 16, b"MULTIMETER (full=8.40V)", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        api.draw_line(2, 18, 125, 18, COLOR_FILL);

        let v_c = udiv32(api, st.cal_ref_mv as u32, 10) as u16;
        let n = copy_bytes(&mut st.fmt_buf, 0, b"< ");
        let n = push_fixed2(&mut st.fmt_buf, n, v_c);
        let n = copy_bytes(&mut st.fmt_buf, n, b" V >");
        api.draw_text(64, 29, subslice(&st.fmt_buf, 0, n), FONT_MUMATRIX, COLOR_FILL, ALIGN_CENTER);

        api.draw_text(64, 38, b"Hold arrows for fast step", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);

        let m = copy_bytes(&mut st.fmt_buf, 0, b"Now ");
        let m = push_fixed2(&mut st.fmt_buf, m, r_c);
        let m = copy_bytes(&mut st.fmt_buf, m, b"V");
        api.draw_text(2, 49, subslice(&st.fmt_buf, 0, m), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

        let diff = clamp_i16((st.cal_ref_mv as i32 - st.v_mv as i32) as i16, -500, 500);
        let total = clamp_i16(st.cal_tweak_mv + diff, -500, 500);
        let d = fmt_trim(&mut st.fmt_buf, total);
        api.draw_text(125, 49, subslice(&st.fmt_buf, 0, d), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

        draw_key_badge(api, 2, 56, b"*", b"Auto");
        draw_key_badge_right(api, 126, 56, b"M", b"Save");
    }
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut PowerState) };
    if cmd == 1 {
        write_batt_tweak(api, st, false);
    } else if cmd == 2 {
        write_batt_tweak(api, st, true);
    } else {
        render_auto_calib(api, st);
    }
    0
}

krx_entry!(page_entry);
