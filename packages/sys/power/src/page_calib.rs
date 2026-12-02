//! P1 v2 Block 4 (`PAGE_CALIB`): Guided Automatic Battery Voltage Calibration.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable,
    krx_entry,
};
use shared::*;

fn save_auto_calib(api: &KrxApiTable, st: &mut PowerState) {
    let diff = (st.cal_ref_mv as i32 - st.v_mv as i32).clamp(-500, 500) as i16;
    let mut bcfg = [0u8; 24];
    let n = api.read_file(b"/pref/battery.cfg", &mut bcfg);
    if n >= 10 {
        let cur = i16::from_le_bytes([byte_at(&bcfg, 8), byte_at(&bcfg, 9)]);
        let next = (cur as i32 + diff as i32).clamp(-500, 500) as i16;
        let bytes = next.to_le_bytes();
        set_byte(&mut bcfg, 8, bytes[0]);
        set_byte(&mut bcfg, 9, bytes[1]);
        if api.write_file(b"/pref/battery.cfg", subslice(&bcfg, 0, n)) {
            st.cal_tweak_mv = next;
            api.show_toast(b"Calibration Saved", 1100);
            return;
        }
    }
    api.show_toast(b"Save Failed", 1000);
}

fn render_auto_calib(api: &KrxApiTable, st: &mut PowerState) {
    api.draw_text(4, 16, b"Set multimeter voltage:", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

    api.draw_rect(22, 20, 84, 15, COLOR_FILL);
    api.clear_corners(22, 20, 84, 15);
    let v_c = udiv32(api, st.cal_ref_mv as u32, 10) as u16;
    let mut n = copy_bytes(&mut st.fmt_buf, 0, b"< ");
    n = push_fixed2(&mut st.fmt_buf, n, v_c);
    n = copy_bytes(&mut st.fmt_buf, n, b" V >");
    api.draw_text(64, 30, subslice(&st.fmt_buf, 0, n), FONT_MUMATRIX, COLOR_FILL, ALIGN_CENTER);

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

    api.fill_rect(24, 49, 80, 13, COLOR_FILL);
    api.clear_corners(24, 49, 80, 13);
    api.draw_text(64, 58, b"Apply Offset", FONT_MUMATRIX, COLOR_CLEAR, ALIGN_CENTER);
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut PowerState) };
    if cmd == 1 {
        save_auto_calib(api, st);
    } else {
        render_auto_calib(api, st);
    }
    0
}

krx_entry!(page_entry);
