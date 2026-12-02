//! P1 v2 Block 2 (`PAGE_LAB`): Cell Load-Sag Internal Resistance Test & Snapshot Logger.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB,
    KrxApiTable, krx_entry, prop,
};
use shared::*;

fn start_sag_test(api: &KrxApiTable, st: &mut PowerState) {
    if st.sag_active == 0 {
        st.sag_v0 = api.prop_get32(prop::BATT_MV) as u16;
        st.sag_i0 = api.prop_get32(prop::BATT_MA) as u16;
        st.sag_saved_torch = api.prop_get(prop::FLASHLIGHT);
        st.sag_ticks = 0;
        st.sag_active = 1;
        let _ = api.prop_set(prop::FLASHLIGHT, 1);
    }
}

fn log_snapshot(api: &KrxApiTable, st: &mut PowerState) {
    let rec = PowerLogRecord {
        uptime_s: st.uptime_s,
        v_mv: st.v_mv,
        i_ma: st.i_ma as i16,
        temp_dc: st.temp_dc,
        r_int_mohm: st.sag_r_mohm,
        pct: st.pct,
        flags: 0,
        _pad: 0,
    };
    let bytes = unsafe {
        core::slice::from_raw_parts(
            &rec as *const PowerLogRecord as *const u8,
            core::mem::size_of::<PowerLogRecord>(),
        )
    };
    if api.append_file(b"/user/battery.hst", bytes) {
        st.log_count = st.log_count.saturating_add(1);
        api.show_toast(b"Snapshot Saved", 1000);
    } else {
        api.show_toast(b"Log Write Error", 1000);
    }
}

fn render_cell_test(api: &KrxApiTable, st: &mut PowerState) {
    api.draw_text(4, 16, b"Internal Resistance (R_int)", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

    if st.sag_active != 0 {
        api.draw_text(64, 30, b"Applying LED Load...", FONT_MUMATRIX, COLOR_FILL, ALIGN_CENTER);
        api.draw_progress_bar(14, 36, 100, 7, st.sag_ticks.saturating_mul(25), true);
        return;
    }

    if st.sag_r_mohm == 0 {
        api.draw_text(64, 30, b"Measures cell voltage sag", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
        api.draw_text(64, 39, b"under controlled load.", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
    } else {
        let mut n = push_u16_dec(&mut st.fmt_buf, 0, st.sag_r_mohm, 1);
        n = copy_bytes(&mut st.fmt_buf, n, b" mOhm");
        api.draw_text(4, 29, subslice(&st.fmt_buf, 0, n), FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);

        let grade = if st.sag_r_mohm < 180 {
            b"GOOD" as &[u8]
        } else if st.sag_r_mohm < 320 {
            b"FAIR"
        } else {
            b"AGED"
        };
        api.draw_text(124, 29, grade, FONT_MUMATRIX, COLOR_FILL, ALIGN_RIGHT);

        let mut d = copy_bytes(&mut st.fmt_buf, 0, b"Drop ");
        d = push_u16_dec(&mut st.fmt_buf, d, st.sag_v0.saturating_sub(st.sag_v1), 1);
        d = copy_bytes(&mut st.fmt_buf, d, b"mV  dI ");
        d = push_u16_dec(&mut st.fmt_buf, d, st.sag_i1.saturating_sub(st.sag_i0), 1);
        d = copy_bytes(&mut st.fmt_buf, d, b"mA");
        api.draw_text(4, 41, subslice(&st.fmt_buf, 0, d), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    }

    api.fill_rect(24, 49, 80, 13, COLOR_FILL);
    api.clear_corners(24, 49, 80, 13);
    let lbl = if st.sag_r_mohm == 0 { b"Run Test" as &[u8] } else { b"Run Again" };
    api.draw_text(64, 58, lbl, FONT_MUMATRIX, COLOR_CLEAR, ALIGN_CENTER);
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut PowerState) };
    match cmd {
        1 => start_sag_test(api, st),
        3 => log_snapshot(api, st),
        _ => render_cell_test(api, st),
    }
    0
}

krx_entry!(page_entry);
