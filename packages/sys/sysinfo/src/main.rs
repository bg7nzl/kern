//! Kern System Info (`sysinfo.krx`, P1 Paged, Continuous Kinetic Single-Scroll).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    KRX_EV_ENCODER, KRX_EV_KEY, KRX_EV_MODAL, KRX_EV_TICK, KRX_OP_EVENT, KRX_OP_EXIT,
    KRX_OP_RENDER, KRX_OP_START, KrxApiTable, KrxEvent, MODAL_RESULT_CONFIRMED,
    MODAL_RESULT_SHEET_SELECTED, Op, key, krx_entry, prop, sub,
};
use shared::*;

static mut STATE: SysInfoState = SysInfoState::new();

#[inline(never)]
fn scroll_by(st: &mut SysInfoState, delta: i16) {
    st.target_y = (st.target_y + delta).clamp(0, MAX_SCROLL);
}

#[inline(never)]
fn on_event(api: &KrxApiTable, st: &mut SysInfoState, ev: &KrxEvent) -> u32 {
    match ev.kind {
        KRX_EV_TICK => {
            st.tick_ctr = st.tick_ctr.wrapping_add(1);
            let diff = st.target_y - st.cur_y;
            if diff != 0 {
                st.cur_y += if diff > 0 { (diff + 1) >> 1 } else { (diff - 1) >> 1 };
                return 1;
            }
            // Refresh live uptime / stack / temp / USB once per second (~30 ticks)
            u32::from((st.tick_ctr & 31) == 0)
        }
        KRX_EV_ENCODER => {
            scroll_by(st, if (ev.payload as i32) < 0 { -16 } else { 16 });
            1
        }
        KRX_EV_KEY => {
            if ev.payload != key::STATE_PRESSED {
                return 0;
            }
            let flip = api.prop_get(prop::NAV_LAYOUT) != 0;
            match ev.key {
                key::EXIT => 0,
                key::UP => {
                    scroll_by(st, if flip { 18 } else { -18 });
                    1
                }
                key::DOWN => {
                    scroll_by(st, if flip { -18 } else { 18 });
                    1
                }
                key::KEY2 => {
                    scroll_by(st, -18);
                    1
                }
                key::KEY8 => {
                    scroll_by(st, 18);
                    1
                }
                key::STAR => {
                    st.ok = u8::from(api.sys_info(&mut st.info));
                    api.show_toast(b"Info Updated", 900);
                    1
                }
                key::MENU | key::KEY5 => {
                    api.show_sheet(
                        MODAL_ACTIONS,
                        b"System Actions",
                        b"Refresh Info\0Regulatory\0Reboot Radio\0DFU Mode\0",
                        0,
                        false,
                    );
                    1
                }
                _ => 0,
            }
        }
        KRX_EV_MODAL => {
            if ev.key == MODAL_ACTIONS && ev.flags == MODAL_RESULT_SHEET_SELECTED {
                match ev.payload {
                    0 => {
                        st.ok = u8::from(api.sys_info(&mut st.info));
                        api.show_toast(b"Info Updated", 900);
                    }
                    1 => {
                        api.show_confirm(
                            MODAL_REG,
                            b"Regulatory",
                            b"FCC Part 15B / 97\nCE RED 2014/53/EU\nHold TX 25mm from face.",
                            b"OK",
                            b"Close",
                            0,
                        );
                    }
                    2 => {
                        api.show_confirm(
                            MODAL_REBOOT,
                            b"Reboot Radio?",
                            b"Restart Kern OS now?",
                            b"Reboot",
                            b"Cancel",
                            0,
                        );
                    }
                    3 => {
                        if !api.launch_pkg(b"/apps/dfu.mod") {
                            let _ = api.call_op(Op::SysCtl, sub::sys_ctl::REBOOT as usize, 1, 0);
                        }
                    }
                    _ => {}
                }
                return 1;
            }
            if ev.key == MODAL_REBOOT && ev.flags == MODAL_RESULT_CONFIRMED {
                let _ = api.call_op(Op::SysCtl, sub::sys_ctl::REBOOT as usize, 0, 0);
                return 1;
            }
            0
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
                    st as *mut SysInfoState as *mut u8,
                    core::mem::size_of::<SysInfoState>(),
                )
            };
            fill_bytes(raw, 0);
            set_title(api, b"System Info");
            st.ok = u8::from(api.sys_info(&mut st.info));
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
            let _ = call_paged(api, PAGE_TOP, st, 0);
            let _ = call_paged(api, PAGE_BOTTOM, st, 0);
            1
        }
        KRX_OP_EXIT => 1,
        _ => 0,
    }
}

krx_entry!(app_entry);
