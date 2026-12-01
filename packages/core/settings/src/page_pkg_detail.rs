//! P1 v2 Block 5 (`PAGE_PKG_DETAIL`): Pure-RAM Package Detail Hero Card Renderer.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable,
    icon, krx_entry, nth_packed_slice,
};
use shared::*;

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SharedState) };
    let hy = 10i16;
    let m = unsafe { &*(st.meta() as *const AppMeta) };
    let buf = subslice_mut(&mut st.sheet_buf, 0, 40);

    let tx: i16 = if m.has_icon16 != 0 {
        api.draw_bitmap(4, hy, 16, 16, &m.icon_16);
        24
    } else {
        let ic = if m.icon_id != 0 {
            m.icon_id
        } else if m.exec_type <= 1 {
            icon::APPS
        } else {
            icon::SYSTEM
        };
        api.draw_icon(5, hy + 4, ic, COLOR_FILL);
        17
    };
    api.draw_text(tx, hy + 7, subslice(&m.name, 0, m.name_len as usize), FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);
    let tb = nth_packed_slice(b"APP\0SVC\0DMN\0DRV\0MOD\0", m.exec_type.saturating_sub(1).min(4));
    api.draw_tag_badge(106, hy, tb, true);

    set_byte(buf, 0, b'v');
    let mut vp = push_u16_dec(buf, 1, m.ver_major as u16, 0);
    set_byte(buf, vp, b'.');
    vp = push_u16_dec(buf, vp + 1, m.ver_minor as u16, 0);
    set_byte(buf, vp, b'.');
    vp = push_u16_dec(buf, vp + 1, m.ver_patch as u16, 0);
    vp = copy_bytes(buf, vp, b" ");
    let is_b = m.size < 1024;
    let v: u16 = if is_b {
        m.size as u16
    } else {
        ((m.size >> 10) as u16) * 10 + ((((m.size & 1023) * 10) >> 10) as u16)
    };
    vp = push_u16_dec(buf, vp, v, u8::from(!is_b));
    set_byte(buf, vp, if is_b { b'B' } else { b'K' });
    vp += 1;
    if m.author_len > 0 && vp + 2 < 38 {
        vp = copy_bytes(buf, vp, b" ");
        vp = copy_bytes(buf, vp, subslice(&m.author, 0, m.author_len as usize));
    }
    api.draw_text(tx, hy + 15, subslice(buf, 0, vp), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

    let mut x = 4i16;
    while x < 124 {
        api.fill_rect(x, hy + 18, 2, 1, COLOR_FILL);
        x += 4;
    }

    api.draw_text(4, 36, subslice(&m.path, 0, m.path_len as usize), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    let prof = nth_packed_slice(b"N0\0P0\0N1\0P1\0", m.profile.wrapping_sub(0x10).min(3));
    api.draw_text(124, 36, prof, FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

    const CAP_NAMES: &[u8] = b"RF\0Aud\0Disp\0Key\0Pwr\0Stor\0Ser\0Pref\0Task\0";
    const CAP_BITS: [u8; 9] = [0, 3, 4, 5, 6, 8, 10, 18, 25];
    let mut cp = copy_bytes(buf, 0, b"Caps: ");
    let cap_start = cp;
    let mut ci = 0usize;
    while ci < 9 {
        let bit = unsafe { *CAP_BITS.get_unchecked(ci) };
        if (m.caps & (1u32 << bit)) != 0 {
            if cp > cap_start && cp + 1 < 34 {
                set_byte(buf, cp, b',');
                cp += 1;
            }
            cp = copy_bytes(buf, cp, nth_packed_slice(CAP_NAMES, ci as u8));
        }
        ci += 1;
    }
    if cp == cap_start {
        cp = copy_bytes(buf, cap_start, b"Sandboxed");
    }
    api.draw_text(4, 44, subslice(buf, 0, cp), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

    let launch_lbl: &[u8] = if m.exec_type >= 2 { b"Run" } else { b"Launch" };
    api.draw_capsule_button(4, 49, 58, 12, launch_lbl, st.detail_btn == 0);
    api.draw_capsule_button(66, 49, 58, 12, b"Remove", st.detail_btn == 1);
    api.fill_rect(0, 0, 128, 8, COLOR_CLEAR);
    0
}

krx_entry!(page_entry);
