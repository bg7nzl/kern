//! P1 Block 1 (`page_pin`): Sleek PIN Entry, Unlock, Setup Wizard & Lockout Renderer.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_CENTER, COLOR_FILL, FONT_TOMTHUMB, KrxApiTable, krx_entry, nth_packed_slice,
};
use shared::*;

fn page_entry(_cmd: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(param as *mut State) };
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
        return 1;
    }

    // Prompt subtitle
    let prompt = nth_packed_slice(
        b"Enter Passcode\0Current Passcode\0Current Passcode\0New Passcode (3-16)\0Confirm Passcode\0",
        st.pin_mode.min(4),
    );
    api.draw_text(64, 17, prompt, FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);

    // Centered rounded PIN slot dots
    let slots = if st.pin_mode == PIN_MODE_UNLOCK && st.expose_len != 0 {
        st.max_len.min(12)
    } else {
        st.len.max(4).min(12)
    };
    let spacing: i16 = if slots > 8 { 9 } else { 12 };
    let start_x = 61 - (((slots as i16) - 1) * spacing) / 2;
    let mut i = 0u8;
    while i < slots {
        let x = start_x + (i as i16) * spacing;
        api.draw_rect(x, 25, 6, 6, COLOR_FILL);
        api.clear_corners(x, 25, 6, 6);
        if i < st.len {
            api.fill_rect(x + 1, 26, 4, 4, COLOR_FILL);
        }
        i += 1;
    }

    // Live error / hint line
    if st.err_ticks > 0 {
        if st.pin_mode == PIN_MODE_NEW_2 {
            api.draw_text(64, 43, b"PINs did not match", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
        } else if st.pin_mode == PIN_MODE_NEW_1 {
            api.draw_text(64, 43, b"Min 3 digits required", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
        } else if st.stealth != 0 {
            api.draw_text(64, 43, b"Wrong passcode", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
        } else {
            let p = copy_bytes(&mut st.msg_buf, 0, b"Wrong PIN (");
            let p = push_u16_dec(&mut st.msg_buf, p, st.failed as u16, 1);
            set_byte(&mut st.msg_buf, p, b'/');
            let p = push_u16_dec(&mut st.msg_buf, p + 1, st.max_tries as u16, 1);
            set_byte(&mut st.msg_buf, p, b')');
            api.draw_text(
                64,
                43,
                subslice(&st.msg_buf, 0, p + 1),
                FONT_TOMTHUMB,
                COLOR_FILL,
                ALIGN_CENTER,
            );
        }
    } else {
        api.draw_text(64, 43, b"Use 0-9 keypad", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
    }

    draw_key_badge(api, 2, 56, b"EXIT", if st.len > 0 { b"Del" } else { b"Back" });
    let ok_lbl: &[u8] = if st.pin_mode == PIN_MODE_NEW_1 {
        b"Next"
    } else if st.pin_mode == PIN_MODE_NEW_2 {
        b"Save"
    } else {
        b"Unlock"
    };
    draw_key_badge_right(api, 126, 56, b"M", ok_lbl);
    1
}

krx_entry!(page_entry);
