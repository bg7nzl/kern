//! `power.mod` — Battery & Power Lab Resident Root (`P1 v2`).
//!
//! Dynamically hooks into `Settings -> Battery` via `hook = "settings.battery"`.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    KRX_EV_ENCODER, KRX_EV_KEY, KRX_EV_TICK, KRX_OP_EVENT, KRX_OP_EXIT, KRX_OP_RENDER,
    KRX_OP_START, KrxApiTable, KrxEvent, key, krx_entry, prop,
};
use shared::*;

static mut STATE: PowerState = PowerState::new();

#[inline(never)]
fn sample_now(api: &KrxApiTable, st: &mut PowerState) {
    let v = api.prop_get32(prop::BATT_MV) as u16;
    let i_ma = api.prop_get32(prop::BATT_MA) as u16;
    let pct = api.prop_get(prop::BATT_PCT);
    let adc = api.prop_get32(prop::BATT_ADC) as u16;
    let temp = api.prop_get32(prop::MCU_TEMP) as i16;

    st.v_mv = v;
    st.i_ma = i_ma;
    st.pct = pct;
    st.adc_raw = adc;
    st.temp_dc = temp;
    if v > 0 {
        if v < st.v_min {
            st.v_min = v;
        }
        if v > st.v_max {
            st.v_max = v;
        }
    }

    let head = st.ring_head as usize;
    unsafe {
        *st.v_ring.get_unchecked_mut(head) = v;
        *st.i_ring.get_unchecked_mut(head) = i_ma;
    }
    st.ring_head = ((head + 1) & (RING_CAP - 1)) as u8;
    if (st.ring_len as usize) < RING_CAP {
        st.ring_len += 1;
    }

    // Live dV/dt in mV/min over the available sample window (500 ms per sample = 120 samples/min)
    if st.ring_len >= 4 {
        let span = (st.ring_len as usize).min(30); // up to 15 seconds window
        let oldest_idx = (st.ring_head as usize + RING_CAP - span) & (RING_CAP - 1);
        let v_old = unsafe { *st.v_ring.get_unchecked(oldest_idx) } as i32;
        let dv = (v as i32) - v_old;
        // scale dv * 120 / span using hardware divider
        let abs_dv = if dv < 0 { (-dv) as u32 } else { dv as u32 };
        let scaled = udiv32(api, abs_dv.saturating_mul(120), span as u32).min(9999) as i16;
        st.dv_dt_mv_min = if dv < 0 { -scaled } else { scaled };
    }
}

#[inline(never)]
fn tick_sag_test(api: &KrxApiTable, st: &mut PowerState) {
    if st.sag_active == 0 {
        return;
    }
    st.sag_ticks = st.sag_ticks.saturating_add(1);
    if st.sag_ticks >= 4 {
        // 2.0 s under controlled LED load: sample V1/I1 and restore torch
        let v1 = api.prop_get32(prop::BATT_MV) as u16;
        let i1 = api.prop_get32(prop::BATT_MA) as u16;
        let _ = api.prop_set(prop::FLASHLIGHT, st.sag_saved_torch);
        st.sag_active = 0;
        let dv = st.sag_v0.saturating_sub(v1) as u32;
        let di = i1.saturating_sub(st.sag_i0).max(10) as u32;
        // R_int (mOhm) = dV (mV) * 1000 / dI (mA)
        st.sag_r_mohm = udiv32(api, dv.saturating_mul(1000), di).min(9999) as u16;
        api.show_toast(b"Load Test Done", 1100);
    }
}

#[inline(never)]
fn on_event(api: &KrxApiTable, st: &mut PowerState, ev: &KrxEvent) -> u32 {
    match ev.kind {
        KRX_EV_TICK => {
            let dt = (ev.payload as u32).max(16);
            st.sample_ms = st.sample_ms.saturating_add(dt);
            if st.sample_ms >= 500 {
                st.sample_ms -= 500;
                st.uptime_s = st.uptime_s.saturating_add(1);
                sample_now(api, st);
                tick_sag_test(api, st);
                return 1;
            }
            0
        }
        KRX_EV_ENCODER => {
            let dir = if (ev.payload as i32) < 0 { -1i8 } else { 1i8 };
            if st.tab == TAB_LAB {
                st.lab_sel = ((st.lab_sel as i8 + dir + 3) % 3) as u8;
            } else {
                st.tab = ((st.tab as i8 + dir + 3) % 3) as u8;
            }
            1
        }
        KRX_EV_KEY => {
            if ev.payload != key::STATE_PRESSED {
                return 0;
            }
            match ev.key {
                key::EXIT => 0,
                key::KEY4 => {
                    st.tab = if st.tab == 0 { 2 } else { st.tab - 1 };
                    1
                }
                key::KEY6 => {
                    st.tab = if st.tab >= 2 { 0 } else { st.tab + 1 };
                    1
                }
                key::UP | key::KEY2 => {
                    if st.tab == TAB_LAB {
                        st.lab_sel = if st.lab_sel == 0 { 2 } else { st.lab_sel - 1 };
                    } else {
                        st.tab = if st.tab == 0 { 2 } else { st.tab - 1 };
                    }
                    1
                }
                key::DOWN | key::KEY8 => {
                    if st.tab == TAB_LAB {
                        st.lab_sel = if st.lab_sel >= 2 { 0 } else { st.lab_sel + 1 };
                    } else {
                        st.tab = if st.tab >= 2 { 0 } else { st.tab + 1 };
                    }
                    1
                }
                key::MENU | key::KEY5 => {
                    if st.tab == TAB_GRAPH {
                        st.graph_mode ^= 1;
                    } else if st.tab == TAB_LAB {
                        let _ = call_page(api, PAGE_LAB, st, 1);
                    }
                    1
                }
                _ => 0,
            }
        }
        _ => 0,
    }
}

fn app_entry(op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    let st = unsafe { &mut *core::ptr::addr_of_mut!(STATE) };
    match op {
        KRX_OP_START => {
            let raw = unsafe {
                core::slice::from_raw_parts_mut(
                    st as *mut PowerState as *mut u8,
                    core::mem::size_of::<PowerState>(),
                )
            };
            let mut i = 0usize;
            while i < raw.len() {
                set_byte(raw, i, 0);
                i += 1;
            }
            st.v_min = 0xFFFF;
            set_title(api, b"Power Lab");
            sample_now(api, st);
            1
        }
        KRX_OP_EVENT => {
            if param.is_null() {
                0
            } else {
                on_event(api, st, unsafe { &*(param as *const KrxEvent) })
            }
        }
        KRX_OP_RENDER => {
            api.clear();
            let pg = match st.tab {
                TAB_GRAPH => PAGE_GRAPH,
                TAB_LAB => PAGE_LAB,
                _ => PAGE_LIVE,
            };
            let _ = call_page(api, pg, st, 0);
            draw_tab_bar(api, st.tab);
            1
        }
        KRX_OP_EXIT => {
            if st.sag_active != 0 {
                let _ = api.prop_set(prop::FLASHLIGHT, st.sag_saved_torch);
                st.sag_active = 0;
            }
            1
        }
        _ => 0,
    }
}

krx_entry!(app_entry);
