//! P1 v2 Block 7 (`PAGE_SC_OPS`): Shortcuts Loader, OptionSheet Opener & `/pref/keys.cfg` Saver.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, KrxDirEntry, icon, krx_entry, nth_packed_slice};
use shared::*;

const SLOT_LABELS: &[u8] =
    b"S1\0S1+\0S2\0S2+\0M+\0F+1\0F+2\0F+3\0F+4\0F+5\0F+6\0F+7\0F+8\0F+9\0F+0\0F+*\0F+M\0F+S1\0F+S2\0";
const CTX_NAMES: &[u8] = b"Global\0VFO\0Home\0Settings\0Apps\0";
const BUILTIN_NAMES: &[u8] = b"None\0Flashlight\0Settings\0Lock Keypad\0Home\0Sleep\0";

#[inline(never)]
fn sc_load(api: &KrxApiTable, st: &mut SharedState) {
    let _ = api.read_file(b"/pref/keys.cfg", &mut st.sc_mut().keys_cfg);
    let mut ent_slot = core::mem::MaybeUninit::<KrxDirEntry>::uninit();
    let ent = unsafe { ent_slot.assume_init_mut() };
    let mut pbuf_slot = core::mem::MaybeUninit::<[u8; 32]>::uninit();
    let pbuf = unsafe { pbuf_slot.assume_init_mut() };
    let mut n = 0usize;
    let mut off = 0u32;
    while n < 8 {
        if api.list_dir_page(b"/apps", off, core::slice::from_mut(ent)) == 0 {
            break;
        }
        off += 1;
        let short = strip_apps_prefix(cstr_slice(&ent.name));
        if is_mod_name(short) {
            continue;
        }
        let pl = copy_bytes(pbuf, 0, b"/apps/");
        let pl = copy_bytes(pbuf, pl, short);
        let full = subslice(pbuf, 0, pl);
        let h = hash_app_path(full);
        let stem = if short.len() > 4 && byte_at(short, short.len() - 4) == b'.' {
            short.len() - 4
        } else {
            short.len()
        };
        let mut aicon = icon::APPS;
        let hdr = subslice_mut(&mut st.sheet_buf, 0, 56);
        if api.read_file_at(full, 0, hdr) >= 56 && rd16(hdr, 0) == 0xDEC0 && rd16(hdr, 24) == 1 {
            let ic = rd16(hdr, 51);
            if ic > 0 && ic < 255 {
                aicon = ic as u8;
            }
        }
        let sc = unsafe { &mut st.cache.sc };
        unsafe {
            *sc.app_hashes.get_unchecked_mut(n) = h;
            *sc.app_icons.get_unchecked_mut(n) = aicon;
        }
        let dst = unsafe { sc.app_names.get_unchecked_mut(n) };
        fill_bytes(dst, 0);
        let _ = copy_bytes(dst, 0, subslice(short, 0, stem));
        let c0 = byte_at(dst, 0);
        if c0 >= b'a' && c0 <= b'z' {
            set_byte(dst, 0, c0 - 32);
        }
        n += 1;
    }
    st.sc_mut().app_n = n as u8;
    st.sel = 0;
    st.sc_scope = 0;
    st.top_row = 0;
    scroll_adjust(st, 0, 21, false);
    enter_view(api, st, VIEW_SHORTCUTS, b"Shortcuts", 16);
}

#[inline(never)]
fn sc_open(api: &KrxApiTable, st: &mut SharedState, row: u8) {
    if row == 0 {
        let tlen = copy_bytes(&mut st.sheet_title, 0, b"Scope");
        let olen = copy_bytes(&mut st.sheet_buf, 0, CTX_NAMES);
        api.show_sheet(
            MODAL_SHORTCUT_SCOPE,
            subslice(&st.sheet_title, 0, tlen),
            subslice(&st.sheet_buf, 0, olen),
            st.sc_scope,
            true,
        );
    } else if row >= 2 {
        let slot = row - 2;
        st.sc_slot = slot;
        let sc = unsafe { &*(st.sc() as *const ShortcutCache) };
        let (cur_act, _) = get_slot_action_override(&sc.keys_cfg, slot, st.sc_scope);
        let mut sel = if cur_act < 6 { cur_act as u8 } else { 0u8 };
        let mut pos = copy_bytes(&mut st.sheet_buf, 0, BUILTIN_NAMES);
        let app_n = (sc.app_n as usize).min(8);
        let mut tcnt = 6u8;
        let mut i = 0usize;
        while i < app_n {
            let nm = cstr_slice(unsafe { sc.app_names.get_unchecked(i) });
            if !nm.is_empty() && pos + nm.len() + 1 < st.sheet_buf.len() {
                if unsafe { *sc.app_hashes.get_unchecked(i) } == cur_act {
                    sel = tcnt;
                }
                pos = copy_bytes(&mut st.sheet_buf, pos, nm);
                set_byte(&mut st.sheet_buf, pos, 0);
                pos += 1;
                tcnt += 1;
            }
            i += 1;
        }
        st.sc_target_count = tcnt;
        let tlen = copy_bytes(&mut st.sheet_title, 0, nth_packed_slice(SLOT_LABELS, slot));
        api.show_sheet(
            MODAL_SHORTCUT_PICK,
            subslice(&st.sheet_title, 0, tlen),
            subslice(&st.sheet_buf, 0, pos),
            sel,
            true,
        );
    }
}

#[inline(never)]
fn sc_apply_pick(api: &KrxApiTable, st: &mut SharedState, pick: u8) {
    let p = pick as usize;
    let target = if p < 6 {
        p as u16
    } else if p - 6 < (st.sc().app_n as usize).min(8) {
        unsafe { *st.sc().app_hashes.get_unchecked(p - 6) }
    } else {
        return;
    };
    let slot = st.sc_slot;
    let scope = st.sc_scope;
    let b = target.to_le_bytes();
    let cfg = &mut st.sc_mut().keys_cfg;
    let mut changed = false;
    if scope == 0 {
        let o = 10 + (slot as usize) * 2;
        set_byte(cfg, o, b[0]);
        set_byte(cfg, o + 1, b[1]);
        changed = true;
    } else {
        let mut i = 0usize;
        while i < 3 {
            let o = 48 + i * 4;
            if (byte_at(cfg, o) == slot && byte_at(cfg, o + 1) == scope) || byte_at(cfg, o + 1) == 0
            {
                set_byte(cfg, o, slot);
                set_byte(cfg, o + 1, if target == 0 { 0 } else { scope });
                set_byte(cfg, o + 2, b[0]);
                set_byte(cfg, o + 3, b[1]);
                changed = true;
                break;
            }
            i += 1;
        }
        if !changed {
            api.show_toast(b"Max 3 rules", 1200);
        }
    }
    if changed {
        save_cfg_crc(api, b"/pref/keys.cfg", &mut st.sc_mut().keys_cfg, 64);
    }
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SharedState) };
    match cmd as u8 {
        CMD_SC_LOAD => sc_load(api, st),
        CMD_SC_OPEN => sc_open(api, st, st.arg0),
        CMD_SC_APPLY_PICK => sc_apply_pick(api, st, st.arg0),
        CMD_SC_TOGGLE_DRAWER => {
            let next = u8::from(byte_at(&st.sc().keys_cfg, 8) == 0);
            set_byte(&mut st.sc_mut().keys_cfg, 8, next);
            save_cfg_crc(api, b"/pref/keys.cfg", &mut st.sc_mut().keys_cfg, 64);
        }
        _ => {}
    }
    0
}

krx_entry!(page_entry);
