//! P1 v2 Block 8 (`PAGE_INFO`): Live Battery & System Telemetry (`Op::SysInfo`, `Op::FsRead(STATS)`).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, KrxFsReq, KrxSysInfo, Op, format_u16_into, krx_entry, sub};
use shared::*;

#[inline(never)]
fn fmt_val<'a>(buf: &'a mut [u8; 20], neg: bool, num: u16, dec: u8, sfx: &[u8]) -> &'a [u8] {
    let off = usize::from(neg);
    if neg {
        set_byte(buf, 0, b'-');
    }
    let dst = unsafe { &mut *(buf.as_mut_ptr().add(off) as *mut [u8; 16]) };
    let len = format_u16_into(num, dec, sfx, dst).len();
    subslice(buf, 0, off + len)
}

#[inline(never)]
fn render_batt_info(api: &KrxApiTable, st: &mut SharedState) {
    let sy = st.cur_y;
    let sel = st.info_sel;
    let mut idx = 0u8;
    while idx < 6 {
        let y = ROW_START_Y + (idx as i16) * ROW_STEP_Y - sy;
        if y > -ROW_STEP_Y && y < 64 {
            let mut neg = false;
            let mut direct: &[u8] = b"";
            let (lbl, num, dec, sfx): (&[u8], u16, u8, &[u8]) = match idx {
                0 => (b"Voltage", (((api.battery_mv() as u32) * 52_429) >> 19) as u16, 2, b"V"),
                1 => (b"Percentage", api.battery_pct() as u16, 0, b"%"),
                2 => (b"Current", api.battery_ma(), 0, b"mA"),
                3 => {
                    direct = if api.is_charging() { b"Charging" } else { b"Discharging" };
                    (b"Status", 0, 0, b"")
                }
                4 => {
                    let t = api.mcu_temp_deci_c();
                    neg = t < 0;
                    (b"Core Temp", if neg { (-t) as u16 } else { t as u16 }, 1, b"C")
                }
                _ => {
                    let tw = st.batt_tweak_mv;
                    neg = tw < 0;
                    (b"Calib Tweak", if neg { (-tw) as u16 } else { tw as u16 }, 0, b"mV")
                }
            };
            let val = if !direct.is_empty() {
                direct
            } else {
                fmt_val(&mut st.fmt_buf, neg, num, dec, sfx)
            };
            draw_row(api, y, lbl, val, (u16::from(idx == sel)) << 8, 0);
        }
        idx += 1;
    }
}

#[inline(never)]
fn render_sys_info(api: &KrxApiTable, st: &mut SharedState) {
    let info = unsafe { &mut *(st.raw_mut().as_mut_ptr() as *mut KrxSysInfo) };
    let has_info = api.sys_info(info);
    let mcu_ptr = info.mcu.as_ptr();

    let mut fs_raw = [0u8; 16];
    let req = KrxFsReq {
        path: core::ptr::null(),
        buf: fs_raw.as_mut_ptr(),
        offset: 0,
        len: 16,
        path_len: 0,
        extra: 0,
    };
    let has_fs = api.call_op(Op::FsRead, sub::fs_read::STATS as usize, &raw const req as usize, 0) >= 16;
    let total_sec = rd16(&fs_raw, 0);
    let used_sec = rd16(&fs_raw, 2);
    let files_cnt = rd16(&fs_raw, 8);

    let sy = st.cur_y;
    let sel = st.info_sel;
    let mut idx = 0u8;
    while idx < 7 {
        let y = ROW_START_Y + (idx as i16) * ROW_STEP_Y - sy;
        if y > -ROW_STEP_Y && y < 64 {
            let mut neg = false;
            let mut direct: &[u8] = b"";
            let (lbl, num, dec, sfx): (&[u8], u16, u8, &[u8]) = match idx {
                0 => {
                    let m = if has_info {
                        cstr_slice(unsafe { core::slice::from_raw_parts(mcu_ptr, 12) })
                    } else {
                        b""
                    };
                    direct = if m.is_empty() { b"PY32F071" } else { m };
                    (b"MCU", 0, 0, b"")
                }
                1 => (b"CPU Clock", (((api.cpu_hz() >> 12) * 1074) >> 18) as u16, 0, b"MHz"),
                2 => (b"Free Stack", api.stack_free() as u16, 0, b"B"),
                3 => {
                    if has_fs {
                        let p = push_u16_dec(&mut st.fmt_buf, 0, used_sec * 4, 0);
                        let p = copy_bytes(&mut st.fmt_buf, p, b"/");
                        let p = push_u16_dec(&mut st.fmt_buf, p, total_sec * 4, 0);
                        let p = copy_bytes(&mut st.fmt_buf, p, b"K");
                        direct = subslice(&st.fmt_buf, 0, p);
                    } else {
                        direct = b"-";
                    }
                    (b"KernFS", 0, 0, b"")
                }
                4 => (b"Files", if has_fs { files_cnt } else { 0 }, 0, b""),
                5 => (b"Battery", (((api.battery_mv() as u32) * 52_429) >> 19) as u16, 2, b"V"),
                _ => {
                    let t = api.mcu_temp_deci_c();
                    neg = t < 0;
                    (b"Core Temp", if neg { (-t) as u16 } else { t as u16 }, 1, b"C")
                }
            };
            let val = if !direct.is_empty() {
                direct
            } else {
                fmt_val(&mut st.fmt_buf, neg, num, dec, sfx)
            };
            draw_row(api, y, lbl, val, (u16::from(idx == sel)) << 8, 0);
        }
        idx += 1;
    }
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SharedState) };
    match cmd as u8 {
        CMD_INFO_BATT => render_batt_info(api, st),
        CMD_INFO_SYS => render_sys_info(api, st),
        _ => {
            // Enter built-in live System Info fallback view
            st.info_sel = 0;
            st.top_row = 0;
            scroll_adjust(st, 0, 7, false);
            enter_view(api, st, VIEW_SYS_INFO, b"System Info", 16);
        }
    }
    0
}

krx_entry!(page_entry);
