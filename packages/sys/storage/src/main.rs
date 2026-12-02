//! Kern Storage & Flash Health Manager (`storage.mod`, P1 Paged, Kinetic Single-Scroll).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    KRX_EV_ENCODER, KRX_EV_KEY, KRX_EV_MODAL, KRX_EV_TICK, KRX_OP_EVENT, KRX_OP_EXIT,
    KRX_OP_RENDER, KRX_OP_START, KrxApiTable, KrxEvent, MODAL_RESULT_CONFIRMED, Op, key, krx_entry,
    prop,
};
use shared::*;

static mut STATE: StorageState = StorageState::new();

#[inline(never)]
fn scroll_by(st: &mut StorageState, delta: i16) {
    let next = (st.target_y + delta).clamp(0, MAX_SCROLL);
    st.target_y = next;
    st.fmt_focused = u8::from(next >= MAX_SCROLL - 8);
}

#[inline(never)]
fn on_event(api: &KrxApiTable, st: &mut StorageState, ev: &KrxEvent) -> u32 {
    match ev.kind {
        KRX_EV_TICK => {
            let diff = st.target_y - st.cur_y;
            if diff != 0 {
                st.cur_y += if diff > 0 { (diff + 1) >> 1 } else { (diff - 1) >> 1 };
                return 1;
            }
            0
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
                key::MENU | key::KEY5 => {
                    if st.fmt_focused != 0 && st.ok != 0 {
                        api.show_confirm(
                            MODAL_FORMAT,
                            b"Format Storage?",
                            b"Erases apps & user data.\nCalibration is preserved.",
                            b"Hold",
                            b"Cancel",
                            1500,
                        );
                    } else {
                        // Scroll smoothly down toward Format button or refresh
                        scroll_by(st, 26);
                    }
                    1
                }
                _ => 0,
            }
        }
        KRX_EV_MODAL => {
            if ev.key == MODAL_FORMAT && ev.flags == MODAL_RESULT_CONFIRMED {
                let rc = api.call_op(Op::FsMeta, 4, 0, 0);
                let _ = call_paged(api, PAGE_SCAN, st, 0);
                api.show_toast(if rc == 0 { b"Storage Formatted" } else { b"Format Failed" }, 1500);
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
                    st as *mut StorageState as *mut u8,
                    core::mem::size_of::<StorageState>(),
                )
            };
            fill_bytes(raw, 0);
            set_title(api, b"Storage");
            let _ = call_paged(api, PAGE_SCAN, st, 0);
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
            let _ = call_paged(api, PAGE_RENDER, st, 0);
            1
        }
        KRX_OP_EXIT => 1,
        _ => 0,
    }
}

krx_entry!(app_entry);
