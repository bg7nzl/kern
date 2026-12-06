//! P1 v2 Block 0 (`PAGE_LIVE`): Continuous Scrollable Battery Hub (Hero Gauge + Settings + Lab).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KRX_WIDGET_MENU_ITEM,
    KrxApiTable, KrxWidget, Op, icon, krx_entry, nth_packed_slice, prop,
};
use shared::*;

#[inline(never)]
fn dt(api: &KrxApiTable, x: i16, y: i16, s: &[u8], f: u8, a: i16) {
    api.draw_text(x, y, s, f, COLOR_FILL, a);
}

#[inline(never)]
fn fmt_signed_mv(val: i16, buf: &mut [u8; 28]) -> usize {
    let mut p = 0usize;
    let mag = if val < 0 {
        set_byte(buf, 0, b'-');
        p = 1;
        (-val) as u16
    } else {
        if val > 0 {
            set_byte(buf, 0, b'+');
            p = 1;
        }
        val as u16
    };
    p = push_u16_dec(buf, p, mag, 1);
    copy_bytes(buf, p, b"mV")
}

#[inline(never)]
fn fmt_volts(api: &KrxApiTable, mv: u16, buf: &mut [u8; 28]) -> usize {
    let vc = udiv32(api, mv as u32, 10) as u16;
    let p = push_fixed2(buf, 0, vc);
    copy_bytes(buf, p, b"V")
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut PowerState) };
    let sy = st.cur_y;
    let cap_mah = st.cap_mah;

    // ── Scrollable Hero Battery Card (y = 10..44) ────────────────────────────
    let hy = 10 - sy;
    if hy + HERO_H > 9 {
        let pct = st.pct.min(100);
        let mut p = push_u16_dec(&mut st.fmt_buf, 0, pct as u16, 1);
        set_byte(&mut st.fmt_buf, p, b'%');
        p += 1;
        dt(api, 4, hy + 7, subslice(&st.fmt_buf, 0, p), FONT_MUMATRIX, ALIGN_LEFT);

        let mut r = fmt_volts(api, st.v_mv, &mut st.fmt_buf);
        set_byte(&mut st.fmt_buf, r, b' ');
        r = push_u16_dec(&mut st.fmt_buf, r + 1, st.i_ma, 1);
        r = copy_bytes(&mut st.fmt_buf, r, b"mA");
        dt(api, 121, hy + 7, subslice(&st.fmt_buf, 0, r), FONT_MUMATRIX, ALIGN_RIGHT);

        let by = hy + 10;
        api.draw_progress_bar(4, by, 114, 10, pct, true);
        api.fill_rect(118, by + 2, 3, 6, COLOR_FILL);

        if cap_mah > 0 {
            let rem = udiv32(api, (cap_mah as u32) * (pct as u32), 100) as u16;
            let mut m = push_u16_dec(&mut st.fmt_buf, 0, rem, 1);
            set_byte(&mut st.fmt_buf, m, b'/');
            m = push_u16_dec(&mut st.fmt_buf, m + 1, cap_mah, 1);
            m = copy_bytes(&mut st.fmt_buf, m, b"mAh");
            dt(api, 4, hy + 29, subslice(&st.fmt_buf, 0, m), FONT_TOMTHUMB, ALIGN_LEFT);

            if api.prop_get(prop::CHARGING) != 0 {
                dt(api, 121, hy + 29, b"Charging", FONT_TOMTHUMB, ALIGN_RIGHT);
            } else {
                let hrs = udiv32(api, rem as u32, (st.i_ma as u32).max(35)).min(999) as u16;
                set_byte(&mut st.fmt_buf, 0, b'~');
                let h = push_u16_dec(&mut st.fmt_buf, 1, hrs, 1);
                set_byte(&mut st.fmt_buf, h, b'h');
                dt(api, 121, hy + 29, subslice(&st.fmt_buf, 0, h + 1), FONT_TOMTHUMB, ALIGN_RIGHT);
            }
        } else {
            dt(api, 4, hy + 29, b"External PSU", FONT_TOMTHUMB, ALIGN_LEFT);
        }
    }

    // ── 12 Scrollable Settings + Diagnostics Rows ────────────────────────────
    const TITLES: &[u8] = b"\
Capacity\0Status Bar\0Deep Sleep\0Power Profile\0Charge Detect\0\
Calib Tweak\0Low Warn\0Cutoff Volt\0\
Live Graph\0Load-Sag Test\0Cell Stats\0Auto Calibrate\0";
    const TOOL_ICONS: [u8; 4] = [icon::SPECTRUM, icon::BATTERY, icon::CLOCK, icon::SYSTEM];

    let mut idx = 0u8;
    while idx < HOME_ITEMS {
        let y = ROW_START_Y + (idx as i16) * ROW_STEP_Y - sy;
        if y > -ROW_STEP_Y && y < 64 {
            let is_sel = idx == st.home_sel;
            let mut flags = u8::from(is_sel);
            let mut ic = 0u8;
            let val: &[u8] = if idx < 4 {
                nth_packed_slice(&st.choice_vals, idx)
            } else {
                match idx {
                    4 => {
                        flags |= FLAG_TOGGLE
                            | if api.prop_get(prop::CHARGE_DETECT) != 0 { FLAG_TOGGLE_ON } else { 0 };
                        b""
                    }
                    5..=7 => {
                        let (val, lo, hi) = if idx == 5 {
                            (st.cal_tweak_mv, -500i16, 500i16)
                        } else if idx == 6 {
                            (st.warn_mv as i16, (st.shut_mv as i16 + 200).max(6000), 7600)
                        } else {
                            (st.shut_mv as i16, 5800, (st.warn_mv as i16 - 200).min(7000))
                        };
                        if is_sel && st.editing != 0 {
                            flags |= FLAG_OUTLINE;
                            if val > lo { flags |= FLAG_ARROW_LEFT; }
                            if val < hi { flags |= FLAG_ARROW_RIGHT; }
                        }
                        let n = if idx == 5 {
                            fmt_signed_mv(val, &mut st.fmt_buf)
                        } else {
                            fmt_volts(api, val as u16, &mut st.fmt_buf)
                        };
                        subslice(&st.fmt_buf, 0, n)
                    }
                    _ => {
                        ic = unsafe { *TOOL_ICONS.get_unchecked(((idx - 8) as usize).min(3)) };
                        if is_sel { flags |= FLAG_CHEVRON; }
                        let (v_num, suf): (u16, &[u8]) = if idx == 9 && st.sag_r_mohm > 0 {
                            (st.sag_r_mohm, b"mO")
                        } else if idx == 10 {
                            (udiv32(api, st.temp_dc.max(0) as u32, 10) as u16, b"C")
                        } else {
                            (0, b"")
                        };
                        if !suf.is_empty() {
                            let p = push_u16_dec(&mut st.fmt_buf, 0, v_num, 1);
                            let p = copy_bytes(&mut st.fmt_buf, p, suf);
                            subslice(&st.fmt_buf, 0, p)
                        } else {
                            b""
                        }
                    }
                }
            };
            let lbl = nth_packed_slice(TITLES, idx);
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

    let total_px = (ROW_START_Y - 10 + (HOME_ITEMS as i16) * ROW_STEP_Y) as u16;
    api.draw_scrollbar(124, 10, 52, sy.max(0) as u16, total_px, 52);
    0
}

krx_entry!(page_entry);
