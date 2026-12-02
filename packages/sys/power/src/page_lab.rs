//! P1 v2 Block 2 (`PAGE_LAB`): Cell Load-Sag Internal Resistance Test & Snapshot Logger.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable, krx_entry,
    prop,
};
use shared::*;

fn start_sag_test(api: &KrxApiTable, st: &mut PowerState) {
    if st.sag_active == 0 {
        st.sag_v0 = api.prop_get32(prop::BATT_MV) as u16;
        st.sag_i0 = api.prop_get32(prop::BATT_MA) as u16;
        st.sag_saved_torch = api.prop_get(prop::FLASHLIGHT);
        st.sag_ticks = 0;
        if st.load_mode != 0 {
            // 50-ohm dummy load / matched antenna TX load-sag pulse
            if !api.prop_set(prop::RF_TX, 1) {
                api.show_toast(b"TX Blocked", 1000);
                return;
            }
        } else {
            let _ = api.prop_set(prop::FLASHLIGHT, 1);
        }
        st.sag_active = 1;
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
    // Top strip: Load impedance mode badge (LED vs 50R Dummy/Ant)
    let mode_tag = if st.load_mode != 0 { b"50R TX" as &[u8] } else { b"LED" };
    draw_key_badge(api, 2, 10, mode_tag, b"Cell R_int");

    if st.sag_active != 0 {
        let msg = if st.load_mode != 0 { b"50 Ohm TX Pulse..." as &[u8] } else { b"Applying LED Load..." };
        api.draw_text(64, 31, msg, FONT_MUMATRIX, COLOR_FILL, ALIGN_CENTER);
        api.draw_progress_bar(14, 38, 100, 7, st.sag_ticks.saturating_mul(25), true);
        return;
    }

    if st.sag_r_mohm == 0 {
        if st.load_mode != 0 {
            api.draw_text(64, 30, b"Connect 50 Ohm dummy", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
            api.draw_text(64, 39, b"or matched antenna first.", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
        } else {
            api.draw_text(64, 30, b"Measures cell voltage sag", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
            api.draw_text(64, 39, b"under controlled load.", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
        }
    } else {
        let mut n = push_u16_dec(&mut st.fmt_buf, 0, st.sag_r_mohm, 1);
        n = copy_bytes(&mut st.fmt_buf, n, b" mOhm");
        api.draw_text(4, 31, subslice(&st.fmt_buf, 0, n), FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);

        let grade = if st.sag_r_mohm < 180 {
            b"GOOD" as &[u8]
        } else if st.sag_r_mohm < 320 {
            b"FAIR"
        } else {
            b"AGED"
        };
        let gw = api.measure_text(grade, FONT_TOMTHUMB) + 4;
        let _ = draw_key_badge_box(api, 126 - gw, 23, grade);

        let mut d = copy_bytes(&mut st.fmt_buf, 0, b"dV ");
        d = push_u16_dec(&mut st.fmt_buf, d, st.sag_v0.saturating_sub(st.sag_v1), 1);
        d = copy_bytes(&mut st.fmt_buf, d, b"mV dI ");
        d = push_u16_dec(&mut st.fmt_buf, d, st.sag_i1.saturating_sub(st.sag_i0), 1);
        d = copy_bytes(&mut st.fmt_buf, d, b"mA ");
        d = push_u16_dec(&mut st.fmt_buf, d, st.sag_load_mw, 1);
        d = copy_bytes(&mut st.fmt_buf, d, b"mW");
        api.draw_text(4, 44, subslice(&st.fmt_buf, 0, d), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    }

    draw_key_badge(api, 2, 56, b"*", if st.load_mode != 0 { b"LED" } else { b"50 Ohm" });
    draw_key_badge_right(api, 126, 56, b"M", if st.sag_r_mohm == 0 { b"Run" } else { b"Again" });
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
