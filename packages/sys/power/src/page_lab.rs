//! P1 v2 Block 2 (`PAGE_LAB`): Internal Resistance Load-Sag Test, Snapshot Logger & Calib Reset.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_TOMTHUMB, KrxApiTable, krx_entry, prop,
};
use shared::*;

fn do_action(api: &KrxApiTable, st: &mut PowerState) {
    match st.lab_sel {
        0 => {
            if st.sag_active == 0 {
                st.sag_v0 = api.prop_get32(prop::BATT_MV) as u16;
                st.sag_i0 = api.prop_get32(prop::BATT_MA) as u16;
                st.sag_saved_torch = api.prop_get(prop::FLASHLIGHT);
                st.sag_ticks = 0;
                st.sag_active = 1;
                let _ = api.prop_set(prop::FLASHLIGHT, 1);
                api.show_toast(b"Testing R_int...", 1500);
            }
        }
        1 => {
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
                api.show_toast(b"Saved Snapshot", 1100);
            } else {
                api.show_toast(b"Log Write Error", 1100);
            }
        }
        _ => {
            // Reset battery voltage tweak to 0 mV in /pref/battery.cfg
            let mut bcfg = [0u8; 24];
            let n = api.read_file(b"/pref/battery.cfg", &mut bcfg);
            if n >= 10 {
                set_byte(&mut bcfg, 8, 0);
                set_byte(&mut bcfg, 9, 0);
                let _ = api.write_file(b"/pref/battery.cfg", subslice(&bcfg, 0, n));
                api.show_toast(b"Calib Reset 0mV", 1100);
            } else {
                api.show_toast(b"No Battery Cfg", 1100);
            }
        }
    }
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut PowerState) };
    if cmd == 1 {
        do_action(api, st);
        return 0;
    }

    // Row 0: Load-Sag R_int test
    let r_val_len = if st.sag_active != 0 {
        copy_bytes(&mut st.fmt_buf, 0, b"Testing..")
    } else if st.sag_r_mohm > 0 {
        let n = push_u16_dec(&mut st.fmt_buf, 0, st.sag_r_mohm, 1);
        copy_bytes(&mut st.fmt_buf, n, b"mOhm")
    } else {
        copy_bytes(&mut st.fmt_buf, 0, b"Run")
    };
    api.draw_menu_item(
        10,
        b"Load-Sag R_int",
        subslice(&st.fmt_buf, 0, r_val_len),
        0,
        u8::from(st.lab_sel == 0),
    );

    // Row 1: Save Snapshot to /user/battery.hst
    let mut s_len = copy_bytes(&mut st.fmt_buf, 0, b"#");
    s_len = push_u16_dec(&mut st.fmt_buf, s_len, st.log_count as u16, 1);
    api.draw_menu_item(
        22,
        b"Log Snapshot",
        subslice(&st.fmt_buf, 0, s_len),
        0,
        u8::from(st.lab_sel == 1),
    );

    // Row 2: Reset Voltage Tweak
    api.draw_menu_item(
        34,
        b"Reset Calib",
        b"0mV",
        0,
        u8::from(st.lab_sel == 2),
    );

    // Health summary footer line
    let health = if st.sag_r_mohm == 0 {
        b"Press MENU to run test" as &[u8]
    } else if st.sag_r_mohm < 180 {
        b"Cell Health: GOOD"
    } else if st.sag_r_mohm < 320 {
        b"Cell Health: FAIR"
    } else {
        b"Cell Health: AGED"
    };
    api.draw_text(4, 51, health, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    if st.sag_active != 0 {
        api.draw_progress_bar(86, 46, 38, 5, st.sag_ticks.saturating_mul(25), true);
    } else {
        let mut mm = push_u16_dec(&mut st.fmt_buf, 0, st.v_min.min(st.v_mv), 1);
        mm = copy_bytes(&mut st.fmt_buf, mm, b"-");
        mm = push_u16_dec(&mut st.fmt_buf, mm, st.v_max, 1);
        api.draw_text(124, 51, subslice(&st.fmt_buf, 0, mm), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    }
    0
}

krx_entry!(page_entry);
