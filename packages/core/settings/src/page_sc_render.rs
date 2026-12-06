//! P1 v2 Block 6 (`PAGE_SC_RENDER`): Pure-RAM 21-Row Shortcuts Renderer (Zero Flash I/O).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, icon, krx_entry, nth_packed_slice};
use shared::*;

const SLOT_LABELS: &[u8] =
    b"S1\0S1+\0S2\0S2+\0M+\0F+1\0F+2\0F+3\0F+4\0F+5\0F+6\0F+7\0F+8\0F+9\0F+0\0F+*\0F+M\0F+S1\0F+S2\0";
const CTX_NAMES: &[u8] = b"Global\0VFO\0Home\0Settings\0Apps\0";
const BUILTIN_NAMES: &[u8] = b"None\0Flashlight\0Settings\0Lock Keypad\0Home\0Sleep\0";
const BUILTIN_ICONS: [u8; 6] = [
    0,
    icon::APP_TORCH,
    icon::APP_SETTINGS,
    icon::SECURITY,
    icon::HOME,
    icon::SLEEP,
];

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SharedState) };
    let sy = st.cur_y;
    let sel = st.sel;
    let scope = st.sc_scope;
    let sc = unsafe { &*(st.sc() as *const ShortcutCache) };
    let app_n = (sc.app_n as usize).min(8);
    let mut row = 0u8;
    while row < 21 {
        let y = ROW_START_Y + (row as i16) * ROW_STEP_Y - sy;
        if y > -ROW_STEP_Y && y < 64 {
            let mut fl = u8::from(row == sel);
            let mut ic = 0u8;
            let (lbl, val): (&[u8], &[u8]) = if row == 0 {
                (b"Scope", nth_packed_slice(CTX_NAMES, scope))
            } else if row == 1 {
                fl |= FLAG_TOGGLE | if byte_at(&sc.keys_cfg, 8) != 0 { FLAG_TOGGLE_ON } else { 0 };
                (b"Show Drawer", b"")
            } else {
                let slot = row - 2;
                fl |= FLAG_SHORTCUT;
                let (act, ov) = get_slot_action_override(&sc.keys_cfg, slot, scope);
                let base_lbl: &[u8] = if act <= 5 {
                    ic = unsafe { *BUILTIN_ICONS.get_unchecked(act as usize) };
                    nth_packed_slice(BUILTIN_NAMES, act as u8)
                } else {
                    ic = icon::APPS;
                    let mut found: &[u8] = b"App";
                    let mut i = 0usize;
                    while i < app_n {
                        if unsafe { *sc.app_hashes.get_unchecked(i) } == act {
                            found = cstr_slice(unsafe { sc.app_names.get_unchecked(i) });
                            let aic = unsafe { *sc.app_icons.get_unchecked(i) };
                            if aic != 0 {
                                ic = aic;
                            }
                            break;
                        }
                        i += 1;
                    }
                    found
                };
                let disp = if ov {
                    set_byte(&mut st.fmt_buf, 0, b'*');
                    let end = copy_bytes(&mut st.fmt_buf, 1, base_lbl);
                    subslice(&st.fmt_buf, 0, end)
                } else {
                    base_lbl
                };
                (nth_packed_slice(SLOT_LABELS, slot), disp)
            };
            draw_row(api, y, lbl, val, (ic as u16) | ((fl as u16) << 8), 0);
        }
        row += 1;
    }
    0
}

krx_entry!(page_entry);
