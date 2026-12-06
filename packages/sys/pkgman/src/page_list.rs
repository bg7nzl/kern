//! P1 Block 3 (`page_list.rs`): Clean Full-Viewport 4-Row Package List with Real 8x8 Icons.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    COLOR_CLEAR, COLOR_FILL, FONT_TOMTHUMB, KRX_WIDGET_MENU_ITEM, KrxApiTable, KrxWidget, Op, icon,
    krx_entry,
};
use shared::*;

fn page_entry(_op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    let st = unsafe { &*(param as *const State) };
    let (total, _, _) = filtered_lookup(st, u16::MAX);

    if total == 0 {
        let msg: &[u8] = if st.scan_done == 0 { b"Scanning /apps..." } else { b"No packages" };
        api.draw_text(64, 36, msg, FONT_TOMTHUMB, COLOR_FILL, 1);
        return 0;
    }

    let n = (st.dir_total as usize).min(CACHE_CAP);
    let mut vis_idx = 0u16;
    let mut i = 0usize;
    while i < n {
        let it = unsafe { st.items.get_unchecked(i) };
        if matches_filter(it.exec_type, st.filter) {
            let y = LIST_TOP_Y + (vis_idx as i16) * ROW_STEP_Y - st.cur_y;
            if y > -ROW_STEP_Y && y < 64 {
                let mut sz = [0u8; 10];
                let sp = push_size_short(&mut sz, 0, it.size);
                let lbl = cstr(&it.name);
                let ic = if it.icon_id != 0 {
                    it.icon_id
                } else if it.exec_type >= 2 {
                    icon::GEAR
                } else {
                    icon::APPS
                };
                let widget = KrxWidget {
                    p0: lbl.as_ptr(),
                    p1: sz.as_ptr(),
                    x: 2,
                    y,
                    len0: lbl.len() as u16,
                    len1: sp as u16,
                    extra: 0,
                    w: 120,
                    h: 13,
                    a: u8::from(vis_idx == st.sel),
                    b: ic,
                    _pad: [0; 2],
                };
                let _ = api.call_op(Op::UiWidget, KRX_WIDGET_MENU_ITEM as usize, &raw const widget as usize, 0);
            }
            vis_idx += 1;
        }
        i += 1;
    }
    api.fill_rect(0, 0, 128, 9, COLOR_CLEAR);
    api.fill_rect(0, 62, 128, 2, COLOR_CLEAR);
    if total > WINDOW_ROWS as u16 {
        api.draw_scrollbar(
            125,
            10,
            52,
            st.cur_y.max(0) as u16,
            (total as u16) * (ROW_STEP_Y as u16),
            (WINDOW_ROWS as u16) * (ROW_STEP_Y as u16),
        );
    }
    0
}

krx_entry!(page_entry);
