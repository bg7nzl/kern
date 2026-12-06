//! P1 Block 1 (`page_inspect.rs`): Package Info & Full Non-Truncated Permissions (`y = 74+`).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{ALIGN_LEFT, COLOR_FILL, FONT_TOMTHUMB, KrxApiTable, krx_entry, nth_packed_slice};
use shared::*;

const CAP_NAMES: &[u8] = b"\
Radio RX\0\
Radio TX (PA)\0\
Storage Read\0\
Storage Write\0\
Storage Admin\0\
Display Direct\0\
Serial / USB\0\
Power Control\0\
Audio Output\0\
Keypad Input\0\
Task Control\0\
Hardware Bus\0\
Factory Calib\0\
Preferences\0";

fn page_entry(_op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    let st = unsafe { &*(param as *const State) };
    let it = &st.detail;
    let sy = st.det_cur_y;
    let mut buf = [0u8; 32];

    // ── Section: PACKAGE INFO (y = 74..128) ─────────────────────────────────
    if sy < 134 && sy + 64 >= 68 {
        sec_hdr(api, 74 - sy, b"PACKAGE INFO", b"");

        let p = copy_bytes(&mut buf, 0, b"/apps/");
        let p = copy_bytes(&mut buf, p, cstr(&it.file));
        kv_row(api, 85 - sy, b"Path", subslice(&buf, 0, p));

        let tname = nth_packed_slice(
            b"User App\0Service\0Daemon\0Driver\0System Module\0",
            it.exec_type.saturating_sub(1).min(4),
        );
        kv_row(api, 95 - sy, b"Type", tname);

        let pname = nth_packed_slice(
            b"N0 Fixed\0P0 Leaf\0N1 Native\0P1 Paged\0",
            it.profile.wrapping_sub(0x10).min(3),
        );
        let pp = copy_bytes(&mut buf, 0, pname);
        let pp = copy_bytes(&mut buf, pp, b" v");
        let pp = push_u16_dec(&mut buf, pp, it.abi as u16, false);
        kv_row(api, 105 - sy, b"Runtime", subslice(&buf, 0, pp));

        let sp = push_u32(api, &mut buf, 0, it.size);
        let sp = copy_bytes(&mut buf, sp, b" B");
        kv_row(api, 115 - sy, b"Size", subslice(&buf, 0, sp));

        let cp = push_hex32(&mut buf, 0, it.crc32);
        kv_row(api, 125 - sy, b"CRC-32", subslice(&buf, 0, cp));
    }

    // ── Section: PERMISSIONS (y = 138+) ─────────────────────────────────────
    if sy + 64 >= 132 {
        let n_caps = count_caps(it.caps);
        let p = push_u16_dec(&mut buf, 0, n_caps as u16, false);
        let p = copy_bytes(&mut buf, p, b" granted");
        sec_hdr(api, 138 - sy, b"PERMISSIONS", subslice(&buf, 0, p));

        let mut row = 0i16;
        let mut ci = 0usize;
        while ci < CAP_COUNT {
            let bit = unsafe { *CAP_BITS.get_unchecked(ci) };
            if (it.caps & (1u32 << bit)) != 0 {
                kv_row(api, 149 + row * 9 - sy, nth_packed_slice(CAP_NAMES, ci as u8), b"Allowed");
                row += 1;
            }
            ci += 1;
        }
        if row == 0 {
            let y0 = 150 - sy;
            if y0 >= 6 && y0 <= 65 {
                api.draw_text(4, y0, b"Sandboxed (no HW access)", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
            }
            row = 1;
        }

        let yfoot = 154 + row * 9 - sy;
        if yfoot >= 6 && yfoot <= 65 {
            api.draw_text(4, yfoot, b"Enforced by kernel ABI.", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        }
    }
    0
}

krx_entry!(page_entry);
