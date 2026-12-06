//! P1 v2 Block 0 (`PAGE_HOME`): Scrollable Calibration Workbench Hub (Hero Health Card + 7 Modules).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB,
    KRX_WIDGET_MENU_ITEM, KrxApiTable, KrxWidget, Op, icon, krx_entry, nth_packed_slice,
};
use shared::*;

fn popcount6(m: u16) -> u16 {
    let mut c = 0u16;
    let mut i = 0u8;
    while i < 6 {
        if (m & (1u16 << i)) != 0 {
            c += 1;
        }
        i += 1;
    }
    c
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut CalibState) };
    let sy = st.cur_y;

    // ── Scrollable Hero Health & Telemetry Card (y = 10..39) ────────────────
    let hy = 10 - sy;
    if hy + HERO_H > 9 {
        api.draw_rect(4, hy, 117, 27, COLOR_FILL);

        // Top line: Integrity / Dirty badge on left, Self-Cal progress on right
        let status_txt: &[u8] = if st.loaded == 0 {
            b"NO FACTORY"
        } else if st.dirty_fac != 0 || st.dirty_ext != 0 {
            b"MODIFIED*"
        } else if st.audit_mask != 0 {
            b"NEEDS FIX"
        } else {
            b"CALIB OK"
        };
        api.draw_text(8, hy + 10, status_txt, FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);

        let done = popcount6(st.ext.self_cal_flags);
        let mut p = push_u16_dec(&mut st.fmt_buf, 0, done, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b"/6 CAL");
        api.draw_text(117, hy + 10, subslice(&st.fmt_buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

        api.draw_line(7, hy + 14, 117, hy + 14, COLOR_FILL);

        // Bottom telemetry strip: XTAL + T_die + estimated T_amb
        let xtal = rd_u16(&st.raw, 0x188) as i16;
        let mut b = copy_bytes(&mut st.fmt_buf, 0, b"XT ");
        b = push_signed_i16(&mut st.fmt_buf, b, xtal);
        api.draw_text(8, hy + 23, subslice(&st.fmt_buf, 0, b), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

        let tamb = st.temp_dc + st.ext.temp_offset_dc - st.ext.theta_cpu_dc;
        let mut t = copy_bytes(&mut st.fmt_buf, 0, b"Ta ");
        t = push_signed_fixed1(&mut st.fmt_buf, t, tamb, false);
        set_byte(&mut st.fmt_buf, t, b'C');
        api.draw_text(117, hy + 23, subslice(&st.fmt_buf, 0, t + 1), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    }

    // ── 7 Workbench Module Rows ─────────────────────────────────────────────
    const TITLES: &[u8] = b"\
Auto-SQL & RSSI\0\
XTAL & AFC Zero\0\
TX PA Power\0\
Audio & Mod\0\
Thermal & VREF\0\
Battery Curve\0\
Audit & Commit\0";
    const ICONS: [u8; 7] = [
        icon::SPECTRUM,
        icon::APP_RADIO,
        icon::UPLOAD,
        icon::AUDIO,
        icon::APP_DIAG,
        icon::BATTERY,
        icon::SYSTEM,
    ];

    let mut idx = 0u8;
    while idx < HOME_ITEMS {
        let y = ROW_START_Y + (idx as i16) * ROW_STEP_Y - sy;
        if y > -ROW_STEP_Y && y < 64 {
            let is_sel = idx == st.home_sel;
            let flags = u8::from(is_sel) | FLAG_CHEVRON;
            let val: &[u8] = if idx == 1 {
                let n = push_signed_i16(&mut st.fmt_buf, 0, rd_u16(&st.raw, 0x188) as i16);
                subslice(&st.fmt_buf, 0, n)
            } else if idx == 4 {
                let n = push_signed_fixed1(&mut st.fmt_buf, 0, st.temp_dc, false);
                set_byte(&mut st.fmt_buf, n, b'C');
                subslice(&st.fmt_buf, 0, n + 1)
            } else if idx == 5 {
                let n = push_u16_dec(&mut st.fmt_buf, 0, rd_u16(&st.raw, 0x146), 1);
                subslice(&st.fmt_buf, 0, n)
            } else if idx == 6 && (st.dirty_fac != 0 || st.dirty_ext != 0) {
                b"Save*"
            } else {
                b""
            };
            let lbl = nth_packed_slice(TITLES, idx);
            let ic = unsafe { *ICONS.get_unchecked(idx as usize) };
            let w = KrxWidget {
                p0: lbl.as_ptr(),
                p1: val.as_ptr(),
                x: 2,
                y,
                len0: lbl.len() as u16,
                len1: val.len() as u16,
                extra: 0,
                w: 120,
                h: 13,
                a: flags,
                b: ic,
                _pad: [0; 2],
            };
            let _ = api.call_op(Op::UiWidget, KRX_WIDGET_MENU_ITEM as usize, &raw const w as usize, 0);
        }
        idx += 1;
    }

    api.fill_rect(0, 0, 128, 9, COLOR_CLEAR);
    let total_px = (ROW_START_Y - 10 + (HOME_ITEMS as i16) * ROW_STEP_Y) as u16;
    api.draw_scrollbar(125, 10, 52, sy.max(0) as u16, total_px, 52);
    0
}

krx_entry!(page_entry);
