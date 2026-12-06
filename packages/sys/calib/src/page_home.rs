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

    // ── Borderless Editorial Header + Contextual Tool Subtitle (y = 10..34) ─
    let hy = 10 - sy;
    if hy + HERO_H > 9 {
        let status_txt: &[u8] = if st.dirty_fac != 0 || st.dirty_ext != 0 {
            b"Unsaved Changes*"
        } else if st.audit_mask != 0 {
            b"Needs Repair"
        } else if st.loaded == 0 {
            b"Using Defaults"
        } else {
            b"Calibrated OK"
        };
        api.draw_text(4, hy + 7, status_txt, FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);

        let done = popcount6(st.ext.self_cal_flags);
        let mut p = push_u16_dec(&mut st.fmt_buf, 0, done, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b"/6");
        api.draw_text(120, hy + 7, subslice(&st.fmt_buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

        // Human-readable subtitle explaining the currently highlighted tool
        let sub = nth_packed_slice(
            b"Tune noise floor & S-meter\0Zero crystal drift via AFC\0Adjust band TX power bias\0Mic gain, VOX & FM dev\0Die sensor & contrast trim\0Fit 6-pt battery ADC curve\0Sign, repair & restore data\0",
            st.home_sel.min(HOME_ITEMS - 1),
        );
        api.draw_text(4, hy + 17, sub, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        api.draw_line(4, hy + 21, 120, hy + 21, COLOR_FILL);
    }

    // ── 7 Workbench Module Rows ─────────────────────────────────────────────
    const TITLES: &[u8] = b"\
Squelch & RSSI\0\
Frequency Trim\0\
TX Power (PA)\0\
Audio & Mic\0\
Thermal & VREF\0\
Battery Curve\0\
Save & Backup\0";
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
                let vc = udiv32(api, st.batt_mv as u32, 10) as u16;
                let n = push_fixed2(&mut st.fmt_buf, 0, vc);
                set_byte(&mut st.fmt_buf, n, b'V');
                subslice(&st.fmt_buf, 0, n + 1)
            } else if idx == 6 {
                if st.dirty_fac != 0 || st.dirty_ext != 0 {
                    b"Save*"
                } else if st.audit_mask != 0 {
                    b"Fix"
                } else {
                    b"OK"
                }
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
