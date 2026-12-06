//! Shared State & Helpers for `passcode.mod` (`P1 v2`).
#![allow(dead_code)]

pub use kern_sdk::util::{
    byte_at, copy_bytes, draw_key_badge, draw_key_badge_right, fill_bytes, push_u16_dec, set_byte,
    set_status_title as set_title, subslice,
};
use kern_sdk::{
    KrxApiTable, Op, SEC_FLAG_AVAILABLE, SEC_FLAG_DIGITS_ONLY, SEC_FLAG_EXPOSE_LEN,
    SEC_FLAG_IS_SET, SEC_FLAG_STEALTH, sub,
};

pub const VIEW_MANAGE: u8 = 0;
pub const VIEW_PIN: u8 = 1;

pub const PIN_MODE_UNLOCK: u8 = 0;
pub const PIN_MODE_VERIFY_CHG: u8 = 1;
pub const PIN_MODE_VERIFY_DIS: u8 = 2;
pub const PIN_MODE_NEW_1: u8 = 3;
pub const PIN_MODE_NEW_2: u8 = 4;

pub const MODAL_ACTION: u8 = 70;
pub const MODAL_TRIES: u8 = 71;
pub const MODAL_DISABLE: u8 = 72;

pub const MANAGE_ITEMS: u8 = 6;
pub const ROW_STEP_Y: i16 = 11;
pub const WINDOW_ROWS: u8 = 4;

pub const CMD_RENDER: u32 = 0;
pub const CMD_OPEN_ACTION: u32 = 1;
pub const CMD_OPEN_TRIES: u32 = 2;
pub const CMD_OPEN_DISABLE: u32 = 3;

#[repr(C, align(4))]
pub struct State {
    pub pin: [u8; 16],
    pub pin_first: [u8; 16],
    pub len: u8,
    pub first_len: u8,
    pub max_len: u8,
    pub view: u8,
    pub pin_mode: u8,
    pub sel: u8,
    pub top: u8,
    pub available: u8,
    pub is_set: u8,
    pub expose_len: u8,
    pub stealth: u8,
    pub digits_only: u8,
    pub max_tries: u8,
    pub failed: u8,
    pub unlocked: u8,
    pub err_ticks: u8,
    pub lockout_ms: u16,
    pub cur_y: i16,
    pub target_y: i16,
    pub _pad: u16,
    pub msg_buf: [u8; 32],
    pub sheet_buf: [u8; 128],
}

pub fn refresh_status(api: &KrxApiTable, st: &mut State) {
    let raw = api.call_op(Op::SysSec, sub::sys_sec::STATUS as usize, 0, 0) as u32;
    st.available = u8::from((raw & SEC_FLAG_AVAILABLE) != 0);
    st.is_set = u8::from((raw & SEC_FLAG_IS_SET) != 0);
    st.expose_len = u8::from((raw & SEC_FLAG_EXPOSE_LEN) != 0);
    st.stealth = u8::from((raw & SEC_FLAG_STEALTH) != 0);
    st.digits_only = u8::from((raw & SEC_FLAG_DIGITS_ONLY) != 0);
    let plen = ((raw >> 8) & 0xFF) as u8;
    st.max_len = if st.expose_len != 0 && plen > 0 { plen.min(16) } else { 16 };
    st.max_tries = (((raw >> 16) & 0xFF) as u8).max(1);
    st.failed = ((raw >> 24) & 0xFF) as u8;
}

pub fn opt_flags_bits(st: &State) -> u8 {
    (if st.expose_len != 0 { 1 << 1 } else { 0 })
        | (if st.stealth != 0 { 1 << 2 } else { 0 })
        | (if st.digits_only != 0 { 1 << 3 } else { 0 })
}

pub fn save_opts(api: &KrxApiTable, st: &mut State) {
    let packed = (opt_flags_bits(st) as usize) | ((st.max_tries as usize) << 8);
    let rc = api.call_op(Op::SysSec, sub::sys_sec::SET_OPTS as usize, packed, 0);
    if rc == 0 {
        refresh_status(api, st);
    } else {
        api.show_toast(b"Vault update failed", 1000);
    }
}
