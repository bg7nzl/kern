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
Save to Flash\0\
Auto-Repair Tables\0\
Restore Backup\0\
Export Backup\0\
Reset Extra Trims\0";

const ACT_SUBS: &[u8] = b"\
Sign & write calib to flash\0\
Fix out-of-range values\0\
Load factory /sys/calib.bak\0\
Copy raw table to /user/\0\
Reset thermal & audio trims\0";

fn prompt_action(api: &KrxApiTable, st: &mut CalibState) -> u32 {
    let sel = st.sub_sel.min(4);
    if sel == 3 {
        // Export to /user/ is non-destructive; signal main to execute immediately.
        return 1;
    }
    let idx = if sel == 4 { 3 } else { sel };
    let title = nth_packed_slice(
        b"Save Calibration?\0Auto-Repair Tables?\0Restore Backup?\0Reset Extra Trims?\0",
        idx,
    );
    let body = nth_packed_slice(
        b"Writes & signs /sys/calib.dat\nwith MAC. Keeps .bak safe.\0Clamps unsafe TX PA & fixes\nbad SQL/battery data in RAM.\0Replaces current RAM values\nwith /sys/calib.bak backup.\0Resets thermal & audio trims\nto defaults. Keeps RF calib.\0",
        idx,
    );
    let (ok_lbl, hold_ms): (&[u8], u16) = if sel == 1 { (b"Repair", 0) } else { (b"Hold", 1000) };
    let tlen = copy_bytes(&mut st.sheet_buf, 0, title);
    let bend = copy_bytes(&mut st.sheet_buf, 24, body);
    let oend = copy_bytes(&mut st.sheet_buf, 96, ok_lbl);
    let cend = copy_bytes(&mut st.sheet_buf, 108, b"Cancel");
    api.show_confirm(
        MODAL_CALIB_ACT,
        subslice(&st.sheet_buf, 0, tlen),
        subslice(&st.sheet_buf, 24, bend),
        subslice(&st.sheet_buf, 96, oend),
        subslice(&st.sheet_buf, 108, cend),
        hold_ms,
    );
    0
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut CalibState) };
    if cmd == 1 {
        return prompt_action(api, st);
    }

    // Top health & dirty status strip
    api.draw_text(
        4,
        15,
        if st.audit_mask == 0 { b"All tables valid" } else { b"Tables need repair" },
        FONT_TOMTHUMB,
        COLOR_FILL,
        ALIGN_LEFT,
    );
    api.draw_text(
        124,
        15,
        if st.dirty_fac != 0 || st.dirty_ext != 0 { b"Unsaved*" } else { b"Saved" },
        FONT_TOMTHUMB,
        COLOR_FILL,
        ALIGN_RIGHT,
    );

    // Contextual human-language subtitle for the highlighted action
    let sub = nth_packed_slice(ACT_SUBS, st.sub_sel.min(4));
    api.draw_text(4, 23, sub, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    api.draw_line(4, 26, 120, 26, COLOR_FILL);

    let mut row = 0u8;
    while row < 2 {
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
            y: 28 + (row as i16) * 13,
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

    api.draw_scrollbar(125, 28, 26, st.sub_top as u16, 5, 2);
    draw_key_badge_right(api, 126, 56, b"M", b"Select");
    0
}

krx_entry!(page_entry);
