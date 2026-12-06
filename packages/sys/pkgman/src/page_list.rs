//! P1 Block 3 (`page_list.rs`): Package List View with Filter/Summary Strip & Real 8x8 Icons.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_TOMTHUMB, KRX_WIDGET_MENU_ITEM,
    KrxApiTable, KrxWidget, Op, icon, krx_entry, nth_packed_slice,
};
use shared::*;

fn page_entry(_op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    let st = unsafe { &*(param as *const State) };
    let (total, _, total_bytes) = filtered_lookup(st, u16::MAX);

    // Clean filter + count + total footprint strip (y = 10..17)
    let mut hdr = [0u8; 28];
    let mut p = copy_bytes(&mut hdr, 0, nth_packed_slice(b"All\0Apps\0Modules\0", st.filter));
    p = copy_bytes(&mut hdr, p, b" (");
    p = push_u16_dec(&mut hdr, p, total, false);
    set_byte(&mut hdr, p, b')');
    api.draw_text(4, 15, subslice(&hdr, 0, p + 1), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

    let mut r = push_size_short(&mut hdr, 0, total_bytes);
    r = copy_bytes(&mut hdr, r, b"  *:Filter");
    api.draw_text(124, 15, subslice(&hdr, 0, r), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    api.draw_line(4, 17, 124, 17, COLOR_FILL);

    if total == 0 {
        let msg: &[u8] = if st.scan_done == 0 { b"Scanning /apps..." } else { b"No packages" };
        api.draw_text(64, 38, msg, FONT_TOMTHUMB, COLOR_FILL, 1);
        return 0;
    }

    let n = (st.dir_total as usize).min(CACHE_CAP);
    let mut vis_idx = 0u16;
    let mut i = 0usize;
    while i < n {
        let it = unsafe { st.items.get_unchecked(i) };
        if matches_filter(it.exec_type, st.filter) {
            let y = LIST_TOP_Y + (vis_idx as i16) * ROW_STEP_Y - st.cur_y;
            if y > LIST_TOP_Y - ROW_STEP_Y && y < 64 {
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
    api.draw_scrollbar(
        125,
        LIST_TOP_Y,
        43,
        st.cur_y.max(0) as u16,
        (total as u16) * (ROW_STEP_Y as u16),
        (WINDOW_ROWS as u16) * (ROW_STEP_Y as u16),
    );
    0
}

krx_entry!(page_entry);
