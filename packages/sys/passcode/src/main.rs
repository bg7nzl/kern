//! Hardened Passcode Security Module (`/apps/passcode.mod`, `P1 v2`).
//!
//! Pinned by its 16-byte Ascon-128 MAC inside the on-die MCU Monotonic Security Vault
//! (`SECVAULT`, `0x0801_FE00..0x0802_0000`) and hooked into `Settings -> Security`.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    KRX_EV_ENCODER, KRX_EV_KEY, KRX_EV_MODAL, KRX_EV_TICK, KRX_OP_EVENT, KRX_OP_EXIT,
    KRX_OP_RENDER, KRX_OP_START, KrxApiTable, KrxEvent, MODAL_RESULT_CONFIRMED,
    MODAL_RESULT_SHEET_SELECTED, Op, key, krx_entry, prop, sub,
};
use shared::*;

static mut STATE: core::mem::MaybeUninit<State> = core::mem::MaybeUninit::uninit();

#[inline(never)]
fn call_block(api: &KrxApiTable, blk: usize, cmd: u32, st: *const State) {
    let addr = api.call_op(Op::ProcExec, sub::proc_exec::PAGED_FAULT as usize, blk, 0);
    if addr != 0 {
        let f: extern "C" fn(u32, &KrxApiTable, *const ()) -> u32 =
            unsafe { core::mem::transmute(addr) };
        let _ = f(cmd, api, st as *const ());
    }
}

fn sync_scroll(api: &KrxApiTable, st: &mut State, anim: bool) {
    if st.sel < st.top {
        st.top = st.sel;
    } else if st.sel >= st.top + WINDOW_ROWS {
        st.top = st.sel - (WINDOW_ROWS - 1);
    }
    st.target_y = (st.top as i16) * ROW_STEP_Y;
    if !anim || api.prop_get(prop::UI_ANIMATIONS) == 0 {
        st.cur_y = st.target_y;
    }
}

fn enter_pin_mode(api: &KrxApiTable, st: &mut State, mode: u8) {
    fill_bytes(&mut st.pin, 0);
    st.len = 0;
    st.err_ticks = 0;
    st.pin_mode = mode;
    st.view = VIEW_PIN;
    set_title(api, if mode == PIN_MODE_UNLOCK { b"Passcode" } else { b"Security" });
}

fn enter_manage(api: &KrxApiTable, st: &mut State) {
    fill_bytes(&mut st.pin, 0);
    fill_bytes(&mut st.pin_first, 0);
    st.len = 0;
    st.first_len = 0;
    st.view = VIEW_MANAGE;
    refresh_status(api, st);
    set_title(api, b"Security");
}

fn digit_for_key(k: u8) -> Option<u8> {
    if k == key::KEY0 {
        Some(b'0')
    } else if k >= key::KEY1 && k <= key::KEY9 {
        Some(b'1' + (k - key::KEY1))
    } else {
        None
    }
}

fn submit_pin(api: &KrxApiTable, st: &mut State) -> u32 {
    if st.pin_mode == PIN_MODE_NEW_1 {
        if st.len < 3 {
            st.err_ticks = 45;
            return 1;
        }
        let n = st.len as usize;
        let _ = copy_bytes(&mut st.pin_first, 0, subslice(&st.pin, 0, n));
        st.first_len = st.len;
        enter_pin_mode(api, st, PIN_MODE_NEW_2);
        return 1;
    }
    if st.pin_mode == PIN_MODE_NEW_2 {
        let mut same = st.len == st.first_len;
        let mut i = 0usize;
        while same && i < st.len as usize {
            if byte_at(&st.pin, i) != byte_at(&st.pin_first, i) {
                same = false;
            }
            i += 1;
        }
        if !same {
            fill_bytes(&mut st.pin, 0);
            st.len = 0;
            st.err_ticks = 45;
            return 1;
        }
        let a2 = (st.len as usize)
            | ((opt_flags_bits(st) as usize) << 16)
            | ((st.max_tries as usize) << 24);
        let rc = api.call_op(Op::SysSec, sub::sys_sec::SET as usize, st.pin.as_ptr() as usize, a2);
        enter_manage(api, st);
        api.show_toast(if rc == 0 { b"Passcode saved" } else { b"Vault save failed" }, 1200);
        return 1;
    }

    if st.len == 0 {
        return 1;
    }
    let rc = api.call_op(
        Op::SysSec,
        sub::sys_sec::VERIFY as usize,
        st.pin.as_ptr() as usize,
        st.len as usize,
    );
    fill_bytes(&mut st.pin, 0);
    st.len = 0;
    if rc == 0 {
        if st.pin_mode == PIN_MODE_UNLOCK {
            st.unlocked = 1;
            return 0;
        } else if st.pin_mode == PIN_MODE_VERIFY_CHG {
            enter_pin_mode(api, st, PIN_MODE_NEW_1);
        } else {
            call_block(api, 0, CMD_OPEN_DISABLE, st as *const State);
        }
        return 1;
    }
    refresh_status(api, st);
    st.err_ticks = 45;
    if rc == 2 || st.failed >= st.max_tries {
        st.lockout_ms = 30_000;
    }
    1
}

fn on_manage_confirm(api: &KrxApiTable, st: &mut State) {
    if st.available == 0 {
        api.show_toast(b"Security vault unavailable", 1200);
        return;
    }
    match st.sel {
        0 => {
            if st.is_set != 0 {
                call_block(api, 0, CMD_OPEN_ACTION, st as *const State);
            } else {
                enter_pin_mode(api, st, PIN_MODE_NEW_1);
            }
        }
        1 => {
            st.expose_len ^= 1;
            save_opts(api, st);
        }
        2 => {
            st.digits_only ^= 1;
            save_opts(api, st);
        }
        3 => {
            st.stealth ^= 1;
            save_opts(api, st);
        }
        4 => {
            call_block(api, 0, CMD_OPEN_TRIES, st as *const State);
        }
        5 => {
            if st.is_set != 0 {
                st.unlocked = 0;
                enter_pin_mode(api, st, PIN_MODE_UNLOCK);
            } else {
                api.show_toast(b"Set a passcode first", 1100);
            }
        }
        _ => {}
    }
}

fn on_event(api: &KrxApiTable, st: &mut State, ev: &KrxEvent) -> u32 {
    if ev.kind == KRX_EV_TICK {
        let mut redraw = false;
        let d = st.target_y - st.cur_y;
        if d != 0 {
            st.cur_y += if d > 0 { (d + 3) >> 2 } else { (d - 3) >> 2 };
            redraw = true;
        }
        let dt = (ev.payload as u16).max(16);
        if st.lockout_ms > 0 {
            st.lockout_ms = st.lockout_ms.saturating_sub(dt);
            redraw = true;
        }
        if st.err_ticks > 0 {
            st.err_ticks -= 1;
            if st.err_ticks == 0 {
                redraw = true;
            }
        }
        return u32::from(redraw);
    }
    if ev.kind == KRX_EV_MODAL {
        if ev.key == MODAL_ACTION && ev.flags == MODAL_RESULT_SHEET_SELECTED {
            enter_pin_mode(
                api,
                st,
                if ev.payload == 0 { PIN_MODE_VERIFY_CHG } else { PIN_MODE_VERIFY_DIS },
            );
            return 1;
        }
        if ev.key == MODAL_TRIES && ev.flags == MODAL_RESULT_SHEET_SELECTED {
            st.max_tries = if ev.payload == 0 { 3 } else if ev.payload == 1 { 5 } else { 10 };
            save_opts(api, st);
            return 1;
        }
        if ev.key == MODAL_DISABLE && ev.flags == MODAL_RESULT_CONFIRMED {
            let a2 = ((opt_flags_bits(st) as usize) << 16) | ((st.max_tries as usize) << 24);
            let rc = api.call_op(Op::SysSec, sub::sys_sec::SET as usize, 0, a2);
            enter_manage(api, st);
            api.show_toast(if rc == 0 { b"Passcode disabled" } else { b"Disable failed" }, 1200);
            return 1;
        }
        return 0;
    }
    if ev.kind == KRX_EV_ENCODER && st.view == VIEW_MANAGE {
        let dir = if (ev.payload as i32) < 0 { -1 } else { 1 };
        st.sel = if dir < 0 {
            if st.sel == 0 { MANAGE_ITEMS - 1 } else { st.sel - 1 }
        } else if st.sel + 1 >= MANAGE_ITEMS {
            0
        } else {
            st.sel + 1
        };
        sync_scroll(api, st, true);
        return 1;
    }
    if ev.kind == KRX_EV_KEY {
        let k = ev.key;
        if ev.payload == key::STATE_RELEASED {
            if k == key::EXIT {
                if st.view == VIEW_MANAGE {
                    return 0;
                }
                if st.lockout_ms > 0 {
                    return 1;
                }
                if st.len > 0 {
                    st.len -= 1;
                    return 1;
                }
                if st.pin_mode == PIN_MODE_UNLOCK {
                    return u32::from(st.unlocked == 0);
                }
                enter_manage(api, st);
                return 1;
            }
            return 0;
        }
        if ev.payload != key::STATE_PRESSED {
            return 0;
        }
        if k == key::EXIT {
            return u32::from(st.view != VIEW_MANAGE);
        }
        if st.view == VIEW_MANAGE {
            let flip = api.prop_get(prop::NAV_LAYOUT) != 0;
            let dir: i8 = if k == key::UP {
                if flip { 1 } else { -1 }
            } else if k == key::DOWN {
                if flip { -1 } else { 1 }
            } else if k == key::KEY2 {
                -1
            } else if k == key::KEY8 {
                1
            } else {
                0
            };
            if dir != 0 {
                st.sel = if dir < 0 {
                    if st.sel == 0 { MANAGE_ITEMS - 1 } else { st.sel - 1 }
                } else if st.sel + 1 >= MANAGE_ITEMS {
                    0
                } else {
                    st.sel + 1
                };
                sync_scroll(api, st, true);
                return 1;
            }
            if k == key::MENU || k == key::KEY5 {
                on_manage_confirm(api, st);
                return 1;
            }
        } else {
            if st.lockout_ms > 0 {
                return 1;
            }
            if let Some(d) = digit_for_key(k) {
                if st.len < st.max_len {
                    set_byte(&mut st.pin, st.len as usize, d);
                    st.len += 1;
                    st.err_ticks = 0;
                    if st.stealth == 0 {
                        api.play_beep(1);
                    }
                    if st.pin_mode == PIN_MODE_UNLOCK && st.expose_len != 0 && st.len == st.max_len {
                        return submit_pin(api, st);
                    }
                }
                return 1;
            }
            if k == key::MENU || k == key::KEY5 {
                return submit_pin(api, st);
            }
        }
    }
    0
}

fn app_entry(op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    let st = unsafe { (*core::ptr::addr_of_mut!(STATE)).assume_init_mut() };
    match op {
        KRX_OP_START => {
            fill_bytes(
                unsafe {
                    core::slice::from_raw_parts_mut(
                        st as *mut State as *mut u8,
                        core::mem::size_of::<State>(),
                    )
                },
                0,
            );
            refresh_status(api, st);
            // Boot unlock passes start_arg == 1; Settings -> Security passes 0
            if (param as usize) == 1 && st.is_set != 0 {
                st.unlocked = 0;
                enter_pin_mode(api, st, PIN_MODE_UNLOCK);
            } else {
                st.unlocked = 1;
                enter_manage(api, st);
            }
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
            call_block(api, if st.view == VIEW_MANAGE { 0 } else { 1 }, CMD_RENDER, st as *const State);
            1
        }
        KRX_OP_EXIT => {
            fill_bytes(&mut st.pin, 0);
            fill_bytes(&mut st.pin_first, 0);
            1
        }
        _ => 0,
    }
}

krx_entry!(app_entry);
