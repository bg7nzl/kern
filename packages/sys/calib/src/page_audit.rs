//! P1 v2 Block 8 (`PAGE_AUDIT`): Audit & Commit View Renderer.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_TOMTHUMB, KRX_WIDGET_MENU_ITEM, KrxApiTable,
    KrxWidget, Op, krx_entry, nth_packed_slice,
};
use shared::*;

const ACT_LABELS: &[u8] = b"\
Commit & Sign MAC\0\
Auto-Sanitize Block\0\
Restore Backup\0\
Export to /user/\0\
Reset Extra Values\0";

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut CalibState) };

    // Top health & dirty status strip
    api.draw_text(
        4,
        15,
        if st.audit_mask == 0 { b"AUDIT: CLEAN" } else { b"AUDIT: ISSUES" },
        FONT_TOMTHUMB,
        COLOR_FILL,
        ALIGN_LEFT,
    );
    if st.dirty_fac != 0 || st.dirty_ext != 0 {
        api.draw_text(124, 15, b"UNSAVED*", FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    }

    let mut row = 0u8;
    while row < 3 {
        let idx = st.sub_top + row;
        if idx >= 5 {
            break;
        }
        let lbl = nth_packed_slice(ACT_LABELS, idx);
        let is_sel = idx == st.sub_sel;
        let val: &[u8] = if idx == 0 && (st.dirty_fac != 0 || st.dirty_ext != 0) {
            b"*"
        } else if idx == 1 && st.audit_mask != 0 {
            b"Fix"
        } else {
            b""
        };
        let w = KrxWidget {
            p0: lbl.as_ptr(),
            p1: val.as_ptr(),
            x: 2,
            y: 17 + (row as i16) * 13,
            len0: lbl.len() as u16,
            len1: val.len() as u16,
            extra: 0,
            w: 120,
            h: 13,
            a: u8::from(is_sel) | FLAG_CHEVRON,
            b: 0,
            _pad: [0; 2],
        };
        let _ = api.call_op(Op::UiWidget, KRX_WIDGET_MENU_ITEM as usize, &raw const w as usize, 0);
        row += 1;
    }

    api.draw_scrollbar(125, 17, 38, st.sub_top as u16, 5, 3);
    draw_key_badge_right(api, 126, 56, b"M", b"Run");
    0
}

krx_entry!(page_entry);
