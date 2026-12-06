//! P1 v2 Block 1 (`PAGE_AUTOSQL`): Live RF Noise-Floor Meters & Autonomous Auto-SQL Self-Calibration.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable, krx_entry,
};
use shared::*;

fn run_auto_sql(api: &KrxApiTable, st: &mut CalibState) {
    sort_u16(&mut st.cap_rssi);
    sort_u8(&mut st.cap_noise);
    sort_u8(&mut st.cap_glitch);

    let p25 = st.cap_rssi[6];
    let p75 = st.cap_rssi[18];
    let floor_r = st.cap_rssi[9]; // lower-median rejects upward EMI bursts
    if p75.saturating_sub(p25) > 24 || floor_r > 150 {
        api.show_toast(b"Carrier! Aborted", 1200);
        return;
    }
    let floor_n = clamp_i16(st.cap_noise[12] as i16, 12, 110) as u8;
    let floor_g = clamp_i16(st.cap_glitch[12] as i16, 4, 120) as u8;

    let is_uhf = st.band_idx != 0;
    let base: usize = if is_uhf { 0x000 } else { 0x060 };
    let def0: u8 = if is_uhf { 0x0A } else { 0x32 };

    set_byte(&mut st.raw, base, def0);
    set_byte(&mut st.raw, base + 16, def0.saturating_sub(5));
    set_byte(&mut st.raw, base + 32, 90);
    set_byte(&mut st.raw, base + 48, 100);
    set_byte(&mut st.raw, base + 64, 100);
    set_byte(&mut st.raw, base + 80, 90);

    let br = floor_r.min(200) as u8;
    let mut lvl = 1usize;
    while lvl <= 9 {
        let l = lvl as u8;
        let or = br.saturating_add(4).saturating_add(l * 3).min(245);
        set_byte(&mut st.raw, base + lvl, or);
        set_byte(&mut st.raw, base + 16 + lvl, or.saturating_sub(3));
        let on = floor_n.saturating_sub(l * 3).max(8);
        set_byte(&mut st.raw, base + 32 + lvl, on);
        set_byte(&mut st.raw, base + 48 + lvl, on.saturating_add(4).min(125));
        let og = floor_g.saturating_sub(l * 2).max(2);
        set_byte(&mut st.raw, base + 80 + lvl, og);
        set_byte(&mut st.raw, base + 64 + lvl, og.saturating_add(3).min(125));
        lvl += 1;
    }

    let rbase: usize = if is_uhf { 0x0C0 } else { 0x0C8 };
    const OFFSETS: [u16; 4] = [6, 22, 46, 76];
    let mut i = 0usize;
    while i < 4 {
        wr_u16(&mut st.raw, rbase + i * 2, floor_r.saturating_add(unsafe { *OFFSETS.get_unchecked(i) }));
        i += 1;
    }

    st.dirty_fac = 1;
    st.dirty_ext = 1;
    st.ext.self_cal_flags |= if is_uhf { SC_SQL_UHF } else { SC_SQL_VHF };
    api.show_toast(if is_uhf { b"UHF Auto-SQL OK" } else { b"VHF Auto-SQL OK" }, 1100);
}

#[inline(never)]
fn draw_meter_row(
    api: &KrxApiTable,
    buf: &mut [u8; 32],
    y: i16,
    lbl: &[u8],
    val: u16,
    max: u16,
    a: u16,
    b: u16,
) {
    api.draw_text(4, y, lbl, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    draw_bar(api, 26, y - 5, 56, 5, val as u32, max as u32);
    let mut p = push_u16_dec(buf, 0, a, 1);
    set_byte(buf, p, b'/');
    p = push_u16_dec(buf, p + 1, b, 1);
    api.draw_text(124, y, subslice(buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
}

fn render(api: &KrxApiTable, st: &mut CalibState) {
    let is_uhf = st.band_idx != 0;
    let base: usize = if is_uhf { 0x000 } else { 0x060 };
    let lvl = clamp_i16(st.sql_lvl as i16, 1, 9) as usize;

    let mut h = copy_bytes(&mut st.fmt_buf, 0, if is_uhf { b"UHF SQL" } else { b"VHF SQL" });
    h = push_u16_dec(&mut st.fmt_buf, h, lvl as u16, 1);
    api.draw_text(4, 16, subslice(&st.fmt_buf, 0, h), FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);

    let r_dbm = st.rssi_dbm + st.ext.rssi_offset_db as i16;
    let mut r = push_signed_i16(&mut st.fmt_buf, 0, r_dbm);
    r = copy_bytes(&mut st.fmt_buf, r, b"dBm");
    api.draw_text(124, 16, subslice(&st.fmt_buf, 0, r), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

    if st.cap_mode == 1 {
        api.draw_text(4, 30, b"Capturing noise floor...", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        draw_bar(api, 4, 34, 120, 8, st.cap_cnt as u32, 24);
    } else {
        let open_r = byte_at(&st.raw, base + lvl) as u16;
        let close_r = byte_at(&st.raw, base + 16 + lvl) as u16;
        let open_n = byte_at(&st.raw, base + 32 + lvl) as u16;
        let open_g = byte_at(&st.raw, base + 80 + lvl) as u16;
        // RSSI row shows open/close thresholds in real dBm (BK4829: raw/2 - 160)
        api.draw_text(4, 26, b"RSSI", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        draw_bar(api, 26, 21, 52, 5, st.rssi_raw as u32, 260);
        let o_dbm = (open_r >> 1) as i16 - 160 + st.ext.rssi_offset_db as i16;
        let c_dbm = (close_r >> 1) as i16 - 160 + st.ext.rssi_offset_db as i16;
        let mut p = push_signed_i16(&mut st.fmt_buf, 0, o_dbm);
        set_byte(&mut st.fmt_buf, p, b'/');
        p = push_signed_i16(&mut st.fmt_buf, p + 1, c_dbm);
        api.draw_text(124, 26, subslice(&st.fmt_buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

        draw_meter_row(api, &mut st.fmt_buf, 36, b"Noise", st.noise as u16, 127, st.noise as u16, open_n);
        draw_meter_row(api, &mut st.fmt_buf, 46, b"Glit", st.glitch as u16, 127, st.glitch as u16, open_g);
    }

    draw_key_badge(api, 2, 56, b"*", if is_uhf { b"VHF" } else { b"UHF" });
    draw_key_badge(api, 39, 56, b"<>", b"Trim");
    draw_key_badge_right(api, 126, 56, b"M", b"Auto");
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut CalibState) };
    if cmd == 2 {
        run_auto_sql(api, st);
    } else if cmd == 3 {
        let base: usize = if st.band_idx != 0 { 0x000 } else { 0x060 };
        let lvl = clamp_i16(st.sql_lvl as i16, 1, 9) as usize;
        let cur = byte_at(&st.raw, base + lvl) as i16;
        let next = clamp_i16(cur + st.adj_dir as i16 * 2, 10, 245) as u8;
        set_byte(&mut st.raw, base + lvl, next);
        set_byte(&mut st.raw, base + 16 + lvl, next.saturating_sub(3));
        st.dirty_fac = 1;
    } else {
        render(api, st);
    }
    0
}

krx_entry!(page_entry);
