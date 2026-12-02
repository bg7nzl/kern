//! P1 v2 Block 7 (`PAGE_DEVICE`): Device Identity (Model/Owner/Tag/Radio ID) & Battery Calib Tweak.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, TEXT_FLAG_DIGITS_ONLY, krx_entry, prop};
use shared::*;

#[inline(never)]
fn dev_prompt(api: &KrxApiTable, st: &mut SharedState, tag: u8) {
    match tag {
        MODAL_TEXT_OWNER => api.prompt_text(tag, b"Owner", cstr_slice(&st.str_fields[5]), 12),
        MODAL_TEXT_TAG => api.prompt_text(tag, b"Tag", cstr_slice(&st.str_fields[6]), 8),
        MODAL_TEXT_RADIO_ID => {
            api.prompt_text_flags(tag, b"Radio ID", cstr_slice(&st.str_fields[7]), 8, TEXT_FLAG_DIGITS_ONLY)
        }
        _ => api.prompt_text(MODAL_TEXT_MODEL, b"Model", cstr_slice(&st.str_fields[4]), 12),
    }
    if (api.prop_get(prop::MODAL_STATE) & 1) == 0 {
        api.show_toast(b"TextInput Off", 1200);
    }
}

#[inline(never)]
fn dev_apply(api: &KrxApiTable, st: &mut SharedState, is_model_pick: bool, arg: u8) {
    let cfg = unsafe { &mut *(st.sheet_buf.as_mut_ptr() as *mut [u8; 80]) };
    if api.read_file(b"/pref/system.cfg", cfg) < 80 {
        return;
    }
    if is_model_pick {
        if arg == 2 {
            dev_prompt(api, st, MODAL_TEXT_MODEL);
            return;
        }
        let m = arg.min(1);
        set_byte(cfg, 1, m);
        st.dev_model_idx = m;
        copy_trimmed(&mut st.str_fields[4], if m == 0 { b"UV-K1" } else { b"UV-K5 V3" });
    } else {
        let txt = unsafe { &mut *(st.fmt_buf.as_mut_ptr() as *mut [u8; 16]) };
        let n = api.get_modal_text(txt);
        let s = subslice(txt, 0, n);
        match arg {
            MODAL_TEXT_OWNER => {
                let f = subslice_mut(cfg, 8, 20);
                fill_bytes(f, b' ');
                let _ = copy_bytes(f, 0, s);
                copy_trimmed(&mut st.str_fields[5], f);
            }
            MODAL_TEXT_TAG => {
                let f = subslice_mut(cfg, 20, 28);
                fill_bytes(f, b' ');
                let _ = copy_bytes(f, 0, s);
                copy_trimmed(&mut st.str_fields[6], f);
            }
            MODAL_TEXT_RADIO_ID => {
                let mut val = 0u32;
                let mut i = 0usize;
                while i < n {
                    let b = byte_at(txt, i);
                    if b >= b'0' && b <= b'9' {
                        val = val.saturating_mul(10).saturating_add((b - b'0') as u32);
                    }
                    i += 1;
                }
                let _ = copy_bytes(cfg, 4, &val.to_le_bytes());
                fill_bytes(&mut st.str_fields[7], 0);
                let _ = format_u32_into(api, val, &mut st.str_fields[7]);
            }
            _ => {
                set_byte(cfg, 1, 2);
                st.dev_model_idx = 2;
                let f = subslice_mut(cfg, 28, 40);
                fill_bytes(f, b' ');
                let _ = copy_bytes(f, 0, s);
                copy_trimmed(&mut st.str_fields[4], f);
            }
        }
    }
    save_cfg_crc(api, b"/pref/system.cfg", cfg, 80);
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SharedState) };
    match cmd as u8 {
        CMD_DEV_MODEL_SHEET => {
            let tlen = copy_bytes(&mut st.sheet_title, 0, b"Model");
            let olen = copy_bytes(&mut st.sheet_buf, 0, b"UV-K1\0UV-K5 V3\0Custom...\0");
            api.show_sheet(
                MODAL_MODEL_PICK,
                subslice(&st.sheet_title, 0, tlen),
                subslice(&st.sheet_buf, 0, olen),
                st.dev_model_idx.min(2),
                true,
            );
            0
        }
        CMD_DEV_TEXT_PROMPT => {
            dev_prompt(api, st, st.arg0);
            0
        }
        CMD_DEV_MODEL_PICK => {
            dev_apply(api, st, true, st.arg0);
            0
        }
        CMD_DEV_TEXT_APPLY => {
            dev_apply(api, st, false, st.arg0);
            0
        }
        CMD_DEV_BATT_TWEAK_SAVE => {
            let ret = st.arg0 as u32;
            let mut cfg = [0u8; 20];
            if api.read_file(b"/pref/battery.cfg", &mut cfg) >= 20 {
                let mv = clamp_i16(st.batt_tweak_mv, -500, 500).to_le_bytes();
                let warn = st.batt_warn_mv.to_le_bytes();
                let shut = st.batt_shut_mv.to_le_bytes();
                set_byte(&mut cfg, 6, mv[0]);
                set_byte(&mut cfg, 7, mv[1]);
                set_byte(&mut cfg, 8, warn[0]);
                set_byte(&mut cfg, 9, warn[1]);
                set_byte(&mut cfg, 10, shut[0]);
                set_byte(&mut cfg, 11, shut[1]);
                save_cfg_crc(api, b"/pref/battery.cfg", &mut cfg, 20);
            }
            ret
        }
        CMD_DEV_VOICE_PROMPT_TOGGLE => {
            let next = u8::from(st.voice_prompt == 0);
            st.voice_prompt = next;
            let mut cfg = [0u8; 80];
            if api.read_file(b"/pref/audio.cfg", &mut cfg) >= 80 {
                set_byte(&mut cfg, 5, next);
                save_cfg_crc(api, b"/pref/audio.cfg", &mut cfg, 80);
            }
            0
        }
        _ => 0,
    }
}

krx_entry!(page_entry);
