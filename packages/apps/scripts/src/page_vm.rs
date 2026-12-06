//! P1 v2 Block 2 (`PAGE_VM`): Sandboxed Permission-Gated Bytecode Runner (Console + Graphical).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{ALIGN_LEFT, COLOR_FILL, FONT_TOMTHUMB, KrxApiTable, Op, krx_entry, prop, sub};
use shared::*;

const STR_TAG: i32 = 0x4000_0000;

#[inline(never)]
fn read_u16(st: &mut ScriptState) -> u16 {
    let p = st.pc as usize;
    st.pc = (p + 2) as u16;
    (byte_at(&st.code, p) as u16) | ((byte_at(&st.code, p + 1) as u16) << 8)
}

#[inline(never)]
fn push(st: &mut ScriptState, v: i32) -> bool {
    let sp = st.sp as usize;
    if sp < MAX_STACK {
        unsafe { *st.stack.get_unchecked_mut(sp) = v };
        st.sp = (sp + 1) as u8;
        true
    } else {
        set_err(st, b"Stack full");
        false
    }
}

#[inline(never)]
fn pop(st: &mut ScriptState) -> i32 {
    if st.sp > 0 {
        st.sp -= 1;
        unsafe { *st.stack.get_unchecked(st.sp as usize) }
    } else {
        0
    }
}

#[inline(never)]
fn val_slice<'a>(st: &'a ScriptState, v: i32, tmp: &'a mut [u8; 12]) -> &'a [u8] {
    if (v & STR_TAG) != 0 {
        let off = ((v >> 8) & 0xFF) as usize;
        let end = (off + ((v & 0xFF) as usize)).min(MAX_STRS);
        subslice(&st.str_pool, off, end)
    } else {
        let p = push_i32_dec(tmp, 0, v);
        subslice(tmp, 0, p)
    }
}
#[inline(never)]
fn push_i32_dec(buf: &mut [u8], mut p: usize, mut v: i32) -> usize {
    if v < 0 {
        if p < buf.len() {
            set_byte(buf, p, b'-');
            p += 1;
        }
        v = v.wrapping_neg();
    }
    let mut tmp = [0u8; 10];
    let mut n = 0usize;
    let mut u = v as u32;
    loop {
        let (q, r) = udiv_mod(u, 10);
        set_byte(&mut tmp, n, b'0' + (r as u8));
        n += 1;
        u = q;
        if u == 0 || n >= 10 {
            break;
        }
    }
    while n > 0 && p < buf.len() {
        n -= 1;
        set_byte(buf, p, byte_at(&tmp, n));
        p += 1;
    }
    p
}

#[inline(never)]
fn udiv_mod(mut num: u32, den: u32) -> (u32, u32) {
    if den == 0 {
        return (0, 0);
    }
    let mut q = 0u32;
    let mut r = 0u32;
    let mut i = 32u8;
    while i > 0 {
        i -= 1;
        r = (r << 1) | ((num >> 31) & 1);
        num <<= 1;
        q <<= 1;
        if r >= den {
            r -= den;
            q |= 1;
        }
    }
    (q, r)
}

const BI_PERM: [u8; 16] = [
    PERM_CONSOLE, PERM_CONSOLE,
    PERM_GFX, PERM_GFX, PERM_GFX, PERM_GFX, PERM_GFX, PERM_GFX,
    PERM_INPUT, 0,
    PERM_AUDIO, PERM_AUDIO,
    PERM_SYS, PERM_SYS, PERM_SYS, 0,
];

#[inline(never)]
fn exec_builtin(api: &KrxApiTable, st: &mut ScriptState, bi: u8, argc: u8) -> bool {
    let mut args = [0i32; 6];
    let n = (argc as usize).min(6);
    let mut k = n;
    while k > 0 {
        k -= 1;
        args[k] = pop(st);
    }
    if bi >= 16 {
        return push(st, 0);
    }
    let req = unsafe { *BI_PERM.get_unchecked(bi as usize) };
    if req != 0 && (st.active_perms & req) == 0 {
        set_err(st, b"PERM DENIED");
        return false;
    }
    if req == PERM_GFX {
        st.gfx_mode = 1;
    }
    let mut ret: i32 = 0;
    match bi {
        BI_PRINT => {
            let mut line = [0u8; CON_COLS];
            let mut p = 0usize;
            let mut i = 0usize;
            while i < n && p + 1 < CON_COLS {
                if i > 0 {
                    set_byte(&mut line, p, b' ');
                    p += 1;
                }
                let mut tmp = [0u8; 12];
                let s = val_slice(st, args[i], &mut tmp);
                let cp = s.len().min(CON_COLS - 1 - p);
                p = copy_bytes(&mut line, p, subslice(s, 0, cp));
                i += 1;
            }
            con_push_line(st, subslice(&line, 0, p));
        }
        BI_CLS => {
            st.con_count = 0;
            st.gfx_mode = 0;
        }
        BI_CLEAR => api.clear(),
        BI_PIXEL | BI_RECT | BI_FILL | BI_LINE => {
            let (s_op, p2, p3, c) = if bi == BI_PIXEL {
                (sub::gfx_draw::FILL_RECT, 1u16, 1u16, args[2])
            } else {
                let s = if bi == BI_RECT {
                    sub::gfx_draw::RECT
                } else if bi == BI_FILL {
                    sub::gfx_draw::FILL_RECT
                } else {
                    sub::gfx_draw::LINE
                };
                (s, args[2] as u16, args[3] as u16, args[4])
            };
            let a0 = (s_op as usize) | (((c & 1) as usize) << 8);
            let a1 = (args[0] as u16 as usize) | ((args[1] as u16 as usize) << 16);
            let a2 = (p2 as usize) | ((p3 as usize) << 16);
            let _ = api.call_op(Op::GfxDraw, a0, a1, a2);
        }
        BI_TEXT => {
            let mut tmp = [0u8; 12];
            let slice = val_slice(st, args[2], &mut tmp);
            api.draw_text(args[0] as i16, args[1] as i16, slice, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        }
        BI_KEY => {
            ret = st.last_key as i32;
            st.last_key = 0;
        }
        BI_WAIT => st.wait_ms = (args[0].max(0) as u32).min(5000) as u16,
        BI_BEEP => api.play_beep((args[0].max(1) as u8).min(5)),
        BI_TORCH => {
            let _ = api.prop_set(prop::FLASHLIGHT, u8::from(args[0] != 0));
        }
        BI_PROP | BI_BATT => {
            let pid = if bi == BI_BATT { prop::BATT_PCT } else { args[0] as u8 };
            ret = api.prop_get(pid) as i32;
        }
        BI_TICK => ret = st.tick_ctr as i32,
        BI_RAND => {
            let mut x = if st.rng_state == 0 { 0x1234_5678 } else { st.rng_state };
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            st.rng_state = x;
            ret = udiv_mod(x, args[0].max(1) as u32).1 as i32;
        }
        _ => {}
    }
    push(st, ret)
}

fn step_vm(api: &KrxApiTable, st: &mut ScriptState) -> u32 {
    if st.vm_state != VM_RUNNING || st.wait_ms > 0 {
        return 0;
    }
    let mut budget = 160u16;
    let clen = st.code_len as usize;
    while budget > 0 && st.vm_state == VM_RUNNING && st.wait_ms == 0 {
        budget -= 1;
        let pc = st.pc as usize;
        if pc >= clen {
            st.vm_state = VM_DONE;
            break;
        }
        let op = byte_at(&st.code, pc);
        st.pc = (pc + 1) as u16;
        match op {
            OP_HALT => {
                st.vm_state = VM_DONE;
                break;
            }
            OP_PUSH_I16 => {
                let v = read_u16(st);
                if !push(st, v as i16 as i32) {
                    break;
                }
            }
            OP_PUSH_STR => {
                let w = read_u16(st);
                if !push(st, STR_TAG | (((w & 0xFF) as i32) << 8) | ((w >> 8) as i32)) {
                    break;
                }
            }
            OP_LOAD => {
                let slot = (byte_at(&st.code, st.pc as usize) as usize).min(MAX_VARS - 1);
                st.pc += 1;
                let v = unsafe { *st.vars.get_unchecked(slot) };
                if !push(st, v) {
                    break;
                }
            }
            OP_STORE => {
                let slot = (byte_at(&st.code, st.pc as usize) as usize).min(MAX_VARS - 1);
                st.pc += 1;
                let v = pop(st);
                unsafe { *st.vars.get_unchecked_mut(slot) = v };
            }
            OP_POP => {
                let _ = pop(st);
            }
            OP_NEG => {
                let a = pop(st);
                let _ = push(st, a.wrapping_neg());
            }
            OP_ADD | OP_SUB | OP_MUL | OP_DIV | OP_MOD | OP_EQ | OP_NE | OP_LT | OP_GT | OP_LE
            | OP_GE => {
                let b = pop(st);
                let a = pop(st);
                let r = match op {
                    OP_ADD => a.wrapping_add(b),
                    OP_SUB => a.wrapping_sub(b),
                    OP_MUL => a.wrapping_mul(b),
                    OP_DIV | OP_MOD => {
                        let (q, r) = udiv_mod(a.unsigned_abs(), b.unsigned_abs());
                        if op == OP_DIV {
                            if (a < 0) ^ (b < 0) { (q as i32).wrapping_neg() } else { q as i32 }
                        } else if a < 0 {
                            (r as i32).wrapping_neg()
                        } else {
                            r as i32
                        }
                    }
                    OP_EQ => i32::from(a == b),
                    OP_NE => i32::from(a != b),
                    OP_LT => i32::from(a < b),
                    OP_GT => i32::from(a > b),
                    OP_LE => i32::from(a <= b),
                    _ => i32::from(a >= b),
                };
                if !push(st, r) {
                    break;
                }
            }
            OP_JMP | OP_JZ => {
                let tgt = read_u16(st);
                if op == OP_JMP || pop(st) == 0 {
                    st.pc = tgt;
                }
            }
            OP_CALL => {
                let w = read_u16(st);
                if !exec_builtin(api, st, (w & 0xFF) as u8, (w >> 8) as u8) {
                    break;
                }
            }
            _ => {
                set_err(st, b"Bad opcode");
                break;
            }
        }
    }
    1
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut ScriptState) };
    step_vm(api, st)
}

krx_entry!(page_entry);
