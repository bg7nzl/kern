//! Hardened Passcode Unlock Module (`/apps/passcode.mod`).
//!
//! Pinned by its 16-byte Ascon-128 MAC inside the on-die MCU Monotonic Security Vault
//! (`SECVAULT`, `0x0801_FE00..0x0802_0000`). Presents a clean, calm PIN entry UI and
//! delegates all cryptographic verification & monotonic attempt tracking to `Op::SysSec`.
#![no_std]
#![no_main]

use kern_sdk::util::{
    byte_at, copy_bytes, draw_key_badge, draw_key_badge_right, fill_bytes, push_u16_dec, set_byte,
    set_status_title, subslice,
};
use kern_sdk::{
    ALIGN_CENTER, COLOR_FILL, FONT_TOMTHUMB, KRX_EV_KEY, KRX_EV_TICK, KRX_OP_EVENT, KRX_OP_EXIT,
    KRX_OP_RENDER, KRX_OP_START, KrxApiTable, KrxEvent, Op, SEC_FLAG_EXPOSE_LEN, SEC_FLAG_IS_SET,
    SEC_FLAG_STEALTH, key, krx_entry, sub,
};

#[repr(C, align(4))]
struct State {
    pin: [u8; 16],
    len: u8,
    max_len: u8,
    expose_len: u8,
    stealth: u8,
    max_tries: u8,
    failed: u8,
    unlocked: u8,
    err_ticks: u8,
    lockout_ms: u16,
    _pad: u16,
    msg_buf: [u8; 32],
}

static mut STATE: core::mem::MaybeUninit<State> = core::mem::MaybeUninit::uninit();

fn refresh_status(api: &KrxApiTable, st: &mut State) {
    let raw = api.call_op(Op::SysSec, sub::sys_sec::STATUS as usize, 0, 0) as u32;
    let is_set = (raw & SEC_FLAG_IS_SET) != 0;
    st.expose_len = u8::from((raw & SEC_FLAG_EXPOSE_LEN) != 0);
    st.stealth = u8::from((raw & SEC_FLAG_STEALTH) != 0);
    let plen = ((raw >> 8) & 0xFF) as u8;
    st.max_len = if st.expose_len != 0 && plen > 0 { plen.min(16) } else { 16 };
    st.max_tries = (((raw >> 16) & 0xFF) as u8).max(1);
    st.failed = ((raw >> 24) & 0xFF) as u8;
    if !is_set {
        st.unlocked = 1;
    }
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
    if st.len == 0 {
        return 0;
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
        st.unlocked = 1;
        return 0;
    }
    refresh_status(api, st);
    st.err_ticks = 45;
    if rc == 2 || st.failed >= st.max_tries {
        st.lockout_ms = 30_000;
    }
    1
}

fn render(api: &KrxApiTable, st: &mut State) {
    api.clear();
    if st.lockout_ms > 0 {
        api.draw_text(64, 24, b"Too many attempts", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
        let secs = (st.lockout_ms + 999) / 1000;
        let p = copy_bytes(&mut st.msg_buf, 0, b"Wait ");
        let p = push_u16_dec(&mut st.msg_buf, p, secs, 1);
        set_byte(&mut st.msg_buf, p, b's');
        api.draw_text(
            64,
            35,
            subslice(&st.msg_buf, 0, p + 1),
            FONT_TOMTHUMB,
            COLOR_FILL,
            ALIGN_CENTER,
        );
        return;
    }

    let slots = if st.expose_len != 0 {
        st.max_len.min(12)
    } else {
        st.len.max(4).min(12)
    };
    let spacing: i16 = if slots > 8 { 9 } else { 12 };
    let start_x = 61 - (((slots as i16) - 1) * spacing) / 2;
    let mut i = 0u8;
    while i < slots {
        let x = start_x + (i as i16) * spacing;
        api.draw_rect(x, 24, 6, 6, COLOR_FILL);
        api.clear_corners(x, 24, 6, 6);
        if i < st.len {
            api.fill_rect(x + 1, 25, 4, 4, COLOR_FILL);
        }
        i += 1;
    }

    if st.err_ticks > 0 {
        if st.stealth != 0 {
            api.draw_text(64, 42, b"Wrong passcode", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
        } else {
            let p = copy_bytes(&mut st.msg_buf, 0, b"Wrong PIN (");
            let p = push_u16_dec(&mut st.msg_buf, p, st.failed as u16, 1);
            set_byte(&mut st.msg_buf, p, b'/');
            let p = push_u16_dec(&mut st.msg_buf, p + 1, st.max_tries as u16, 1);
            set_byte(&mut st.msg_buf, p, b')');
            api.draw_text(
                64,
                42,
                subslice(&st.msg_buf, 0, p + 1),
                FONT_TOMTHUMB,
                COLOR_FILL,
                ALIGN_CENTER,
            );
        }
    } else {
        api.draw_text(64, 42, b"Enter PIN with 0-9", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
    }

    draw_key_badge(api, 2, 56, b"EXIT", b"Del");
    draw_key_badge_right(api, 126, 56, b"M", b"Unlock");
}

fn on_event(api: &KrxApiTable, st: &mut State, ev: &KrxEvent) -> u32 {
    if ev.kind == KRX_EV_TICK {
        let mut redraw = false;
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
    if ev.kind == KRX_EV_KEY && ev.payload == key::STATE_PRESSED {
        if st.lockout_ms > 0 {
            return 1;
        }
        let k = ev.key;
        if let Some(d) = digit_for_key(k) {
            if st.len < st.max_len {
                set_byte(&mut st.pin, st.len as usize, d);
                st.len += 1;
                st.err_ticks = 0;
                if st.stealth == 0 {
                    api.play_beep(1);
                }
                if st.expose_len != 0 && st.len == st.max_len {
                    return submit_pin(api, st);
                }
            }
            return 1;
        }
        if k == key::EXIT {
            if st.len > 0 {
                st.len -= 1;
                return 1;
            }
            // Only allow exiting when unlocked; while locked, EXIT never bypasses the gate!
            return u32::from(st.unlocked == 0);
        }
        if k == key::MENU || k == key::KEY5 {
            return submit_pin(api, st);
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
            set_status_title(api, b"Passcode");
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
            render(api, st);
            1
        }
        KRX_OP_EXIT => {
            fill_bytes(&mut st.pin, 0);
            let _ = byte_at(&st.pin, 0);
            1
        }
        _ => 0,
    }
}

krx_entry!(app_entry);
