//! P1 v2 Block 0 (`PAGE_LIVE`): Battery Home Dashboard (Live Hero + 13px Kern Menu).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_MUMATRIX, KRX_WIDGET_MENU_ITEM, KrxApiTable,
    KrxWidget, Op, icon, krx_entry, nth_packed_slice,
};
use shared::*;

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut PowerState) };

    // Live Hero strip (y = 9..24): Voltage | Current | SOC% + Progress Bar
    let v_c = udiv32(api, st.v_mv as u32, 10) as u16;
    let mut n = push_fixed2(&mut st.fmt_buf, 0, v_c);
    n = copy_bytes(&mut st.fmt_buf, n, b"V  ");
    n = push_u16_dec(&mut st.fmt_buf, n, st.i_ma, 1);
    n = copy_bytes(&mut st.fmt_buf, n, b"mA");
    api.draw_text(4, 17, subslice(&st.fmt_buf, 0, n), FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);

    let mut pn = push_u16_dec(&mut st.fmt_buf, 0, st.pct as u16, 1);
    pn = copy_bytes(&mut st.fmt_buf, pn, b"%");
    api.draw_text(124, 17, subslice(&st.fmt_buf, 0, pn), FONT_MUMATRIX, COLOR_FILL, ALIGN_RIGHT);

    api.draw_progress_bar(4, 20, 120, 4, st.pct.min(100), true);

    // 3 visible comfortable 13px Kern menu rows (y = 25, 38, 51) with complete 8x8 system icons
    const TITLES: &[u8] = b"Live Graph\0Cell Test\0Auto Calibrate\0Deep Stats\0";
    const ICONS: [u8; 4] = [icon::SPECTRUM, icon::BATTERY, icon::SYSTEM, icon::CLOCK];

    let mut row = 0u8;
    while row < 3 {
        let idx = st.home_top + row;
        if idx >= HOME_ITEMS {
            break;
        }
        let lbl = nth_packed_slice(TITLES, idx);
        let is_sel = idx == st.home_sel;
        let val_len = match idx {
            1 if st.sag_r_mohm > 0 => {
                let p = push_u16_dec(&mut st.fmt_buf, 0, st.sag_r_mohm, 1);
                copy_bytes(&mut st.fmt_buf, p, b"mO")
            }
            3 => {
                let p = push_signed_fixed1(&mut st.fmt_buf, 0, st.temp_dc, false);
                copy_bytes(&mut st.fmt_buf, p, b"C")
            }
            _ => 0,
        };
        let ic = unsafe { *ICONS.get_unchecked(idx as usize) };
        let w = KrxWidget {
            p0: lbl.as_ptr(),
            p1: st.fmt_buf.as_ptr(),
            x: 2,
            y: 25 + (row as i16) * 13,
            len0: lbl.len() as u16,
            len1: val_len as u16,
            extra: 0,
            w: 120,
            h: 13,
            a: if is_sel { 1 | 2 } else { 0 },
            b: ic,
            _pad: [0; 2],
        };
        let _ = api.call_op(Op::UiWidget, KRX_WIDGET_MENU_ITEM as usize, &raw const w as usize, 0);
        row += 1;
    }
    api.draw_scrollbar(124, 25, 39, st.home_top as u16, HOME_ITEMS as u16, 3);
    0
}

krx_entry!(page_entry);
