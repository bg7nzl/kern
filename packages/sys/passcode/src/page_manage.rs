//! P1 Block 0 (`page_manage`): Full-Height Security Settings Menu & Action Modals for `passcode.mod`.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    COLOR_CLEAR, KRX_WIDGET_MENU_ITEM, KrxApiTable, KrxWidget, Op, krx_entry, nth_packed_slice,
};
use shared::*;

const FLAG_SEL: u8 = 1 << 0;
const FLAG_CHEVRON: u8 = 1 << 1;
const FLAG_TOGGLE: u8 = 1 << 3;
const FLAG_TOGGLE_ON: u8 = 1 << 4;

const LABELS: &[u8] =
    b"Passcode\0Show Length\0Only Digits\0Dimmed Lock\0Max Tries\0Test Lock Screen\0";

fn render_manage(api: &KrxApiTable, st: &mut State) {
    api.clear();
    let mut i = 0u8;
    while i < MANAGE_ITEMS {
        let y = 10 + (i as i16) * ROW_STEP_Y - st.cur_y;
        if y >= 9 && y < 55 {
            let lbl = nth_packed_slice(LABELS, i);
            let mut flags = u8::from(i == st.sel);
            let val: &[u8] = if i == 0 {
                flags |= FLAG_CHEVRON;
                if st.is_set != 0 { b"On" } else { b"Off" }
            } else if i == 1 {
                flags |= FLAG_TOGGLE | if st.expose_len != 0 { FLAG_TOGGLE_ON } else { 0 };
                b""
            } else if i == 2 {
                flags |= FLAG_TOGGLE | if st.digits_only != 0 { FLAG_TOGGLE_ON } else { 0 };
                b""
            } else if i == 3 {
                flags |= FLAG_TOGGLE | if st.stealth != 0 { FLAG_TOGGLE_ON } else { 0 };
                b""
            } else if i == 4 {
                flags |= FLAG_CHEVRON;
                let n = push_u16_dec(&mut st.msg_buf, 0, st.max_tries as u16, 1);
                subslice(&st.msg_buf, 0, n)
            } else {
                flags |= FLAG_CHEVRON;
                b""
            };
            let w = KrxWidget {
                p0: lbl.as_ptr(),
                p1: val.as_ptr(),
                x: 2,
                y,
                len0: lbl.len() as u16,
                len1: val.len() as u16,
                extra: 0,
                w: 120,
                h: 11,
                a: flags,
                b: 0,
                _pad: [0; 2],
            };
            let _ = api.call_op(Op::UiWidget, KRX_WIDGET_MENU_ITEM as usize, &raw const w as usize, 0);
        }
        i += 1;
    }

    api.fill_rect(0, 0, 128, 9, COLOR_CLEAR);
    api.fill_rect(0, 55, 128, 9, COLOR_CLEAR);
    api.draw_scrollbar(
        125,
        10,
        44,
        st.cur_y.max(0) as u16,
        (MANAGE_ITEMS as u16) * (ROW_STEP_Y as u16),
        44,
    );
    draw_key_badge_right(api, 126, 56, b"M", b"Select");
}

fn page_entry(cmd: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(param as *mut State) };
    if cmd == CMD_OPEN_ACTION {
        let t = copy_bytes(&mut st.sheet_buf, 0, b"Passcode");
        let o = copy_bytes(&mut st.sheet_buf, 16, b"Change Passcode\0Disable Passcode\0");
        api.show_sheet(
            MODAL_ACTION,
            subslice(&st.sheet_buf, 0, t),
            subslice(&st.sheet_buf, 16, o),
            0,
            false,
        );
    } else if cmd == CMD_OPEN_TRIES {
        let t = copy_bytes(&mut st.sheet_buf, 0, b"Max Tries");
        let o = copy_bytes(&mut st.sheet_buf, 16, b"3 Attempts\05 Attempts\010 Attempts\0");
        let cur = if st.max_tries <= 3 { 0 } else if st.max_tries <= 5 { 1 } else { 2 };
        api.show_sheet(
            MODAL_TRIES,
            subslice(&st.sheet_buf, 0, t),
            subslice(&st.sheet_buf, 16, o),
            cur,
            true,
        );
    } else if cmd == CMD_OPEN_DISABLE {
        let t = copy_bytes(&mut st.sheet_buf, 0, b"Disable Passcode?");
        let b = copy_bytes(
            &mut st.sheet_buf,
            24,
            b"Removes boot lock from MCU\nsecurity vault.",
        );
        let ok = copy_bytes(&mut st.sheet_buf, 96, b"Hold");
        let ca = copy_bytes(&mut st.sheet_buf, 108, b"Cancel");
        api.show_confirm(
            MODAL_DISABLE,
            subslice(&st.sheet_buf, 0, t),
            subslice(&st.sheet_buf, 24, b),
            subslice(&st.sheet_buf, 96, ok),
            subslice(&st.sheet_buf, 108, ca),
            1000,
        );
    } else {
        render_manage(api, st);
    }
    1
}

krx_entry!(page_entry);
