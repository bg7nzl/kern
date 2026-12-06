//! `usb_hid.mod` — Installable USB HID Keyboard / Radio Macro Pad (`0 B` Resident Flash).
#![no_std]
#![no_main]

use kern_sdk::util::{
    byte_at, copy_bytes, draw_key_badge_right, fill_bytes, push_u16_dec, set_status_title,
    subslice,
};
use kern_sdk::types::KrxUsbExt;
use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KRX_EV_KEY,
    KRX_EV_TICK, KRX_OP_EVENT, KRX_OP_EXIT, KRX_OP_RENDER, KRX_OP_START, KrxApiTable, KrxEvent,
    key, krx_entry, nth_packed_slice, prop,
};

/// Standard USB 2.0 HID Boot Keyboard Configuration Descriptor (34 bytes, EP1 IN = 0x81).
const HID_CFG_DESC: [u8; 34] = [
    // Config Descriptor (9 B)
    0x09, 0x02, 34, 0x00, 0x01, 0x01, 0x00, 0x80, 0x32,
    // Interface Descriptor (9 B): Class 3 (HID), SubClass 1 (Boot), Protocol 1 (Keyboard)
    0x09, 0x04, 0x00, 0x00, 0x01, 0x03, 0x01, 0x01, 0x00,
    // HID Descriptor (9 B): Report Desc len = 45 B
    0x09, 0x21, 0x11, 0x01, 0x00, 0x01, 0x22, 45, 0x00,
    // Endpoint Descriptor (7 B): EP1 IN (0x81), Interrupt, 8 B, 10 ms poll
    0x07, 0x05, 0x81, 0x03, 0x08, 0x00, 0x0A,
];

/// Standard 45-byte USB HID Boot Keyboard Report Descriptor (8-byte report: mod, 0, key0..5).
const HID_REP_DESC: [u8; 45] = [
    0x05, 0x01, // Usage Page (Generic Desktop)
    0x09, 0x06, // Usage (Keyboard)
    0xA1, 0x01, // Collection (Application)
    0x05, 0x07, //   Usage Page (Key Codes)
    0x19, 0xE0, //   Usage Minimum (224)
    0x29, 0xE7, //   Usage Maximum (231)
    0x15, 0x00, //   Logical Minimum (0)
    0x25, 0x01, //   Logical Maximum (1)
    0x75, 0x01, //   Report Size (1)
    0x95, 0x08, //   Report Count (8)
    0x81, 0x02, //   Input (Data, Variable, Absolute)
    0x95, 0x01, //   Report Count (1)
    0x75, 0x08, //   Report Size (8)
    0x81, 0x01, //   Input (Constant)
    0x95, 0x06, //   Report Count (6)
    0x75, 0x08, //   Report Size (8)
    0x15, 0x00, //   Logical Minimum (0)
    0x25, 0x65, //   Logical Maximum (101)
    0x05, 0x07, //   Usage Page (Key Codes)
    0x19, 0x00, //   Usage Minimum (0)
    0x29, 0x65, //   Usage Maximum (101)
    0x81, 0x00, //   Input (Data, Array)
    0xC0,       // End Collection
];

const MODES: &[u8] = b"Macro Keypad\0PTT -> Space\0Media Keys\0";

#[repr(C, align(4))]
struct HidState {
    ext: KrxUsbExt,
    cfg: [u8; 34],
    rep: [u8; 45],
    mode: u8,
    pending_rel: u8,
    sent_cnt: u16,
    last_hid: u8,
    fmt: [u8; 24],
}

static mut STATE: core::mem::MaybeUninit<HidState> = core::mem::MaybeUninit::uninit();

#[inline(never)]
fn send_report(api: &KrxApiTable, mod_bits: u8, keycode: u8) -> bool {
    let mut rpt = [mod_bits, 0, keycode, 0, 0, 0, 0, 0];
    api.usb_ep_io(1, true, rpt.as_mut_ptr(), 8) == 8
}

#[inline(never)]
fn poll_hid_setup(api: &KrxApiTable) {
    let mut setup = [0u8; 8];
    while api.usb_poll_setup(&mut setup) {
        let req = byte_at(&setup, 1);
        if req == 0x0A || req == 0x0B || req == 0x09 {
            // SET_IDLE / SET_PROTOCOL / SET_REPORT -> ZLP ACK
            api.usb_ep0_reply(core::ptr::null(), 0);
        } else if req == 0x01 {
            // GET_REPORT -> 8 zero bytes
            let zero = [0u8; 8];
            api.usb_ep0_reply(zero.as_ptr(), 8);
        } else if req == 0x03 {
            // GET_PROTOCOL -> 1 (Report)
            let p = [1u8];
            api.usb_ep0_reply(p.as_ptr(), 1);
        } else {
            api.usb_ep0_reply(1 as *const u8, 0); // STALL
        }
    }
}

#[inline(never)]
fn map_key_hid(mode: u8, k: u8) -> (u8, u8) {
    // Returns (modifier_bits, HID_usage_id)
    if mode == 1 {
        return match k {
            key::MENU | key::KEY5 | key::PTT => (0, 0x2C), // Space (PC PTT)
            key::STAR => (0x01, 0x10),                     // Ctrl+M (Mic Mute)
            _ => (0, 0),
        };
    }
    if mode == 2 {
        return match k {
            key::MENU | key::KEY5 => (0, 0x2C), // Play/Pause (Space)
            key::KEY4 => (0, 0x50),             // Left
            key::KEY6 => (0, 0x4F),             // Right
            key::KEY2 => (0, 0x52),             // Up
            key::KEY8 => (0, 0x51),             // Down
            _ => (0, 0),
        };
    }
    // Mode 0: Numeric + Enter/Space Macro Keypad
    match k {
        key::KEY1 => (0, 0x1E),
        key::KEY2 => (0, 0x1F),
        key::KEY3 => (0, 0x20),
        key::KEY4 => (0, 0x21),
        key::KEY5 => (0, 0x22),
        key::KEY6 => (0, 0x23),
        key::KEY7 => (0, 0x24),
        key::KEY8 => (0, 0x25),
        key::KEY9 => (0, 0x26),
        key::KEY0 => (0, 0x27),
        key::MENU => (0, 0x28), // Enter
        key::STAR => (0, 0x2A), // Backspace
        _ => (0, 0),
    }
}

fn app_entry(op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    let st = unsafe { (*core::ptr::addr_of_mut!(STATE)).assume_init_mut() };
    match op {
        KRX_OP_START => {
            let raw = unsafe {
                core::slice::from_raw_parts_mut(
                    st as *mut HidState as *mut u8,
                    core::mem::size_of::<HidState>(),
                )
            };
            fill_bytes(raw, 0);
            let _ = copy_bytes(&mut st.cfg, 0, &HID_CFG_DESC);
            let _ = copy_bytes(&mut st.rep, 0, &HID_REP_DESC);
            st.ext = KrxUsbExt {
                cfg_ptr: st.cfg.as_ptr(),
                rep_ptr: st.rep.as_ptr(),
                cfg_len: 34,
                rep_len: 45,
                in_ep_mask: 1 << 1,
                out_ep_mask: 0,
                _pad: [0; 2],
            };
            let _ = api.usb_attach(&st.ext);
            set_status_title(api, b"USB HID");
            1
        }
        KRX_OP_EVENT => {
            if param.is_null() {
                return 0;
            }
            let ev = unsafe { &*(param as *const KrxEvent) };
            if ev.kind == KRX_EV_TICK {
                poll_hid_setup(api);
                if st.pending_rel != 0 && send_report(api, 0, 0) {
                    st.pending_rel = 0;
                    return 1;
                }
                return 0;
            }
            if ev.kind == KRX_EV_KEY {
                if ev.payload == key::STATE_RELEASED && ev.key == key::EXIT {
                    api.usb_detach();
                    return 0;
                }
                if ev.payload != key::STATE_PRESSED || ev.key == key::EXIT {
                    return 0;
                }
                if ev.key == key::UP || ev.key == key::DOWN {
                    let d: i8 = if ev.key == key::UP { -1 } else { 1 };
                    let mut m = (st.mode as i8) + d;
                    if m < 0 {
                        m = 2;
                    } else if m > 2 {
                        m = 0;
                    }
                    st.mode = m as u8;
                    return 1;
                }
                let (m_bits, hid) = map_key_hid(st.mode, ev.key);
                if hid != 0 && send_report(api, m_bits, hid) {
                    st.pending_rel = 1;
                    st.last_hid = hid;
                    st.sent_cnt = st.sent_cnt.wrapping_add(1);
                    return 1;
                }
            }
            0
        }
        KRX_OP_RENDER => {
            api.clear();
            let conn = api.prop_get(prop::USB_CONNECTED) != 0;
            api.draw_text(
                64,
                19,
                nth_packed_slice(MODES, st.mode),
                FONT_MUMATRIX,
                COLOR_FILL,
                ALIGN_CENTER,
            );
            api.draw_text(
                64,
                31,
                if conn { b"HID Active (EP1)" } else { b"Connect USB-C..." },
                FONT_TOMTHUMB,
                COLOR_FILL,
                ALIGN_CENTER,
            );
            let p = copy_bytes(&mut st.fmt, 0, b"Keys sent: ");
            let p = push_u16_dec(&mut st.fmt, p, st.sent_cnt, 1);
            api.draw_text(64, 41, subslice(&st.fmt, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
            api.fill_rect(0, 53, 128, 11, COLOR_CLEAR);
            api.draw_text(3, 61, b"UP/DN:Mode", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
            draw_key_badge_right(api, 125, 55, b"E", b"CDC");
            1
        }
        KRX_OP_EXIT => {
            api.usb_detach();
            1
        }
        _ => 0,
    }
}

krx_entry!(app_entry);
