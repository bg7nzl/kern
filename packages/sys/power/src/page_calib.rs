//! P1 v2 Block 4 (`PAGE_CALIB`): Guided Automatic Battery Voltage Calibration.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable,
    krx_entry,
};
use shared::*;

fn write_batt_tweak(api: &KrxApiTable, st: &mut PowerState, reset_zero: bool) {
    let mut bcfg = [0u8; 20];
    if api.read_file(b"/pref/battery.cfg", &mut bcfg) >= 20 {
        let cur = i16::from_le_bytes([byte_at(&bcfg, 6), byte_at(&bcfg, 7)]);
        let next = if reset_zero {
            0i16
        } else {
            let diff = (st.cal_ref_mv as i32 - st.v_mv as i32).clamp(-500, 500);
            (cur as i32 + diff).clamp(-500, 500) as i16
        };
        let nb = next.to_le_bytes();
        set_byte(&mut bcfg, 6, nb[0]);
        set_byte(&mut bcfg, 7, nb[1]);
        let crc = api.crc32(subslice(&bcfg, 0, 16)).to_le_bytes();
        let _ = copy_bytes(&mut bcfg, 16, &crc);
        if api.write_file(b"/pref/battery.cfg", &bcfg) {
            st.cal_tweak_mv = next;
            let _ = api.call_op(kern_sdk::Op::SysQuery, kern_sdk::sub::sys_query::RELOAD as usize, 0, 0);
            api.show_toast(if reset_zero { b"Offset Reset" } else { b"Calibration Saved" }, 1000);
            return;
        }
    }
    api.show_toast(b"Save Failed", 1000);
}

fn render_auto_calib(api: &KrxApiTable, st: &mut PowerState) {
    api.draw_text(4, 15, b"Multimeter Voltage", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    let mut a = copy_bytes(&mut st.fmt_buf, 0, b"ADC ");
    a = push_u16_dec(&mut st.fmt_buf, a, st.adc_raw, 1);
    api.draw_text(124, 15, subslice(&st.fmt_buf, 0, a), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

    // Airy centered multimeter target readout (no clunky box!)
    let v_c = udiv32(api, st.cal_ref_mv as u32, 10) as u16;
    let mut n = copy_bytes(&mut st.fmt_buf, 0, b"< ");
    n = push_fixed2(&mut st.fmt_buf, n, v_c);
    n = copy_bytes(&mut st.fmt_buf, n, b" V >");
    api.draw_text(64, 31, subslice(&st.fmt_buf, 0, n), FONT_MUMATRIX, COLOR_FILL, ALIGN_CENTER);

    // Live radio readout vs computed offset
    let diff = (st.cal_ref_mv as i32 - st.v_mv as i32).clamp(-500, 500) as i16;
    let mut m = copy_bytes(&mut st.fmt_buf, 0, b"Read ");
    m = push_u16_dec(&mut st.fmt_buf, m, st.v_mv, 1);
    m = copy_bytes(&mut st.fmt_buf, m, b"mV  Off ");
    let abs_d = if diff < 0 {
        m = copy_bytes(&mut st.fmt_buf, m, b"-");
        (-diff) as u16
    } else {
        m = copy_bytes(&mut st.fmt_buf, m, b"+");
        diff as u16
    };
    m = push_u16_dec(&mut st.fmt_buf, m, abs_d, 1);
    api.draw_text(64, 44, subslice(&st.fmt_buf, 0, m), FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);

    draw_key_badge(api, 2, 56, b"*", b"Zero");
    draw_key_badge_right(api, 126, 56, b"M", b"Apply");
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut PowerState) };
    match cmd {
        1 => write_batt_tweak(api, st, false),
        2 => write_batt_tweak(api, st, true),
        _ => render_auto_calib(api, st),
    }
    0
}

krx_entry!(page_entry);
