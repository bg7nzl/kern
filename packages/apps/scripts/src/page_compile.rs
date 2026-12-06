//! P1 v2 Block 1 (`PAGE_COMPILE`): Embedded Single-Pass Script Compiler to Compact Stack Bytecode.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, krx_entry};
use shared::*;

struct Compiler<'a> {
    st: &'a mut ScriptState,
    pos: usize,
    len: usize,
    err: bool,
}

#[inline(always)]
fn is_alpha(c: u8) -> bool {
    (c >= b'a' && c <= b'z') || (c >= b'A' && c <= b'Z') || c == b'_'
}

#[inline(always)]
fn is_alnum(c: u8) -> bool {
    is_alpha(c) || (c >= b'0' && c <= b'9')
}

#[inline(always)]
fn hash_ident(src: &[u8], s: usize, e: usize) -> u16 {
    let mut h: u16 = 5381;
    let mut i = s;
    while i < e {
        h = h.wrapping_mul(33).wrapping_add(byte_at(src, i) as u16);
        i += 1;
    }
    if h == 0 { 1 } else { h }
}

impl<'a> Compiler<'a> {
    #[inline(always)]
    fn peek(&self) -> u8 {
        if self.pos < self.len { byte_at(&self.st.src, self.pos) } else { 0 }
    }

    fn skip_ws(&mut self, nl: bool) {
        while self.pos < self.len {
            let c = self.peek();
            if c == b' ' || c == b'\t' || c == b'\r' || (nl && (c == b'\n' || c == b';')) {
                self.pos += 1;
            } else if c == b'#' {
                while self.pos < self.len && self.peek() != b'\n' {
                    self.pos += 1;
                }
            } else {
                break;
            }
        }
    }

    #[inline(always)]
    fn skip_hws(&mut self) {
        self.skip_ws(false);
    }

    #[inline(always)]
    fn skip_all_ws(&mut self) {
        self.skip_ws(true);
    }

    fn emit(&mut self, b: u8) {
        let cl = self.st.code_len as usize;
        if cl < MAX_CODE {
            set_byte(&mut self.st.code, cl, b);
            self.st.code_len = (cl + 1) as u16;
        } else {
            self.fail(1);
        }
    }

    fn emit2(&mut self, a: u8, b: u8) {
        self.emit(a);
        self.emit(b);
    }

    fn emit_u16(&mut self, v: u16) {
        self.emit2((v & 0xFF) as u8, (v >> 8) as u8);
    }

    fn patch_u16(&mut self, at: u16, v: u16) {
        let a = at as usize;
        if a + 1 < MAX_CODE {
            set_byte(&mut self.st.code, a, (v & 0xFF) as u8);
            set_byte(&mut self.st.code, a + 1, (v >> 8) as u8);
        }
    }

    fn fail(&mut self, code: u8) {
        if !self.err {
            self.err = true;
            self.st.vm_state = VM_ERR;
            let dst = unsafe { self.st.con_lines.get_unchecked_mut(0) };
            let p = copy_bytes(dst, 0, b"Compile err #");
            set_byte(dst, p, b'0' + code);
            set_byte(dst, p + 1, 0);
            self.st.con_count = 1;
        }
    }

    fn read_ident(&mut self) -> (usize, usize) {
        self.skip_hws();
        let s = self.pos;
        while self.pos < self.len && is_alnum(self.peek()) {
            self.pos += 1;
        }
        (s, self.pos)
    }

    fn is_kw(&self, s: usize, e: usize, a: u8, b: u8, l: usize) -> bool {
        e - s == l && byte_at(&self.st.src, s) == a && byte_at(&self.st.src, s + 1) == b
    }

    fn lookup_var(&mut self, h: u16) -> u8 {
        let mut i = 0usize;
        let vc = self.st.var_count as usize;
        while i < vc {
            if unsafe { *self.st.var_hashes.get_unchecked(i) } == h {
                return i as u8;
            }
            i += 1;
        }
        if vc < MAX_VARS {
            unsafe {
                *self.st.var_hashes.get_unchecked_mut(vc) = h;
                *self.st.vars.get_unchecked_mut(vc) = 0;
            }
            self.st.var_count = (vc + 1) as u8;
            return vc as u8;
        }
        self.fail(2);
        0
    }

    fn lookup_builtin(&self, s: usize, e: usize) -> u8 {
        const BUILTINS: &[u8] =
            b"print\0cls\0clear\0pixel\0rect\0fill\0line\0text\0key\0wait\0beep\0torch\0prop\0batt\0tick\0rand\0";
        let mut id = 0u8;
        let mut p = 0usize;
        while p < BUILTINS.len() {
            let mut q = p;
            while q < BUILTINS.len() && byte_at(BUILTINS, q) != 0 {
                q += 1;
            }
            if q - p == e - s {
                let mut k = 0usize;
                while k < e - s && byte_at(&self.st.src, s + k) == byte_at(BUILTINS, p + k) {
                    k += 1;
                }
                if k == e - s {
                    return id;
                }
            }
            p = q + 1;
            id += 1;
        }
        0xFF
    }

    fn parse_primary(&mut self) {
        self.skip_hws();
        let c = self.peek();
        if c == b'"' {
            self.pos += 1;
            let off = self.st.str_len as usize;
            let mut n = 0usize;
            while self.pos < self.len && self.peek() != b'"' && self.peek() != b'\n' {
                if off + n < MAX_STRS {
                    let ch = self.peek();
                    set_byte(&mut self.st.str_pool, off + n, ch);
                    n += 1;
                }
                self.pos += 1;
            }
            if self.peek() == b'"' {
                self.pos += 1;
            }
            self.st.str_len = (off + n) as u16;
            self.emit(OP_PUSH_STR);
            self.emit2(off as u8, n as u8);
            return;
        }
        if c == b'(' {
            self.pos += 1;
            self.parse_expr();
            self.skip_hws();
            if self.peek() == b')' {
                self.pos += 1;
            }
            return;
        }
        if c == b'-' {
            self.pos += 1;
            self.parse_primary();
            self.emit(OP_NEG);
            return;
        }
        if c >= b'0' && c <= b'9' {
            let mut v = 0i32;
            while self.pos < self.len {
                let d = self.peek();
                if d >= b'0' && d <= b'9' {
                    v = v.wrapping_mul(10).wrapping_add((d - b'0') as i32);
                    self.pos += 1;
                } else {
                    break;
                }
            }
            self.emit(OP_PUSH_I16);
            self.emit_u16(v as i16 as u16);
            return;
        }
        if is_alpha(c) {
            let (s, e) = self.read_ident();
            self.skip_hws();
            if self.peek() == b'(' {
                let bi = self.lookup_builtin(s, e);
                if bi == 0xFF {
                    self.fail(3);
                    return;
                }
                self.pos += 1;
                let mut argc = 0u8;
                self.skip_hws();
                if self.peek() != b')' {
                    loop {
                        self.parse_expr();
                        argc = argc.wrapping_add(1);
                        self.skip_hws();
                        if self.peek() == b',' {
                            self.pos += 1;
                        } else {
                            break;
                        }
                    }
                }
                if self.peek() == b')' {
                    self.pos += 1;
                }
                self.emit(OP_CALL);
                self.emit2(bi, argc);
            } else {
                let h = hash_ident(&self.st.src, s, e);
                let slot = self.lookup_var(h);
                self.emit2(OP_LOAD, slot);
            }
            return;
        }
        self.fail(4);
    }

    fn parse_bin(&mut self, is_mul: bool) {
        if is_mul {
            self.parse_primary();
        } else {
            self.parse_bin(true);
        }
        while !self.err {
            self.skip_hws();
            let c = self.peek();
            let op = match (is_mul, c) {
                (true, b'*') => OP_MUL,
                (true, b'/') => OP_DIV,
                (true, b'%') => OP_MOD,
                (false, b'+') => OP_ADD,
                (false, b'-') => OP_SUB,
                _ => return,
            };
            self.pos += 1;
            if is_mul {
                self.parse_primary();
            } else {
                self.parse_bin(true);
            }
            self.emit(op);
        }
    }

    fn parse_expr(&mut self) {
        self.parse_bin(false);
        self.skip_hws();
        let c0 = self.peek();
        let c1 = if self.pos + 1 < self.len { byte_at(&self.st.src, self.pos + 1) } else { 0 };
        let op = if c0 == b'=' && c1 == b'=' {
            OP_EQ
        } else if c0 == b'!' && c1 == b'=' {
            OP_NE
        } else if c0 == b'<' {
            if c1 == b'=' { OP_LE } else { OP_LT }
        } else if c0 == b'>' {
            if c1 == b'=' { OP_GE } else { OP_GT }
        } else {
            0
        };
        if op != 0 {
            self.pos += if op == OP_LT || op == OP_GT { 1 } else { 2 };
            self.parse_bin(false);
            self.emit(op);
        }
    }

    fn parse_assign(&mut self, s: usize, e: usize) {
        let slot = self.lookup_var(hash_ident(&self.st.src, s, e));
        self.skip_hws();
        if self.peek() == b'=' {
            self.pos += 1;
            self.parse_expr();
            self.emit2(OP_STORE, slot);
        } else {
            self.fail(5);
        }
    }

    fn parse_block(&mut self, stop_on_end: bool) {
        while !self.err {
            self.skip_all_ws();
            if self.pos >= self.len {
                break;
            }
            let save = self.pos;
            let (s, e) = self.read_ident();
            if e == s {
                self.fail(6);
                break;
            }
            if stop_on_end && self.is_kw(s, e, b'e', b'n', 3) {
                return;
            }
            if self.is_kw(s, e, b'l', b'e', 3) {
                let (vs, ve) = self.read_ident();
                self.parse_assign(vs, ve);
            } else if self.is_kw(s, e, b'i', b'f', 2) || self.is_kw(s, e, b'w', b'h', 5) {
                let is_while = byte_at(&self.st.src, s) == b'w';
                let loop_top = self.st.code_len;
                self.parse_expr();
                self.emit(OP_JZ);
                let jz_at = self.st.code_len;
                self.emit_u16(0);
                self.parse_block(true);
                if is_while {
                    self.emit(OP_JMP);
                    self.emit_u16(loop_top);
                }
                let after = self.st.code_len;
                self.patch_u16(jz_at, after);
            } else {
                self.skip_hws();
                if self.peek() == b'='
                    && (self.pos + 1 >= self.len || byte_at(&self.st.src, self.pos + 1) != b'=')
                {
                    self.parse_assign(s, e);
                } else {
                    self.pos = save;
                    self.parse_expr();
                    self.emit(OP_POP);
                }
            }
        }
    }
}

fn page_entry(_cmd: u32, _api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut ScriptState) };
    st.code_len = 0;
    st.str_len = 0;
    st.var_count = 0;
    st.pc = 0;
    st.sp = 0;
    st.wait_ms = 0;
    st.gfx_mode = 0;
    st.con_count = 0;
    let slen = st.src_len as usize;
    let mut c = Compiler { st, pos: 0, len: slen, err: false };
    c.parse_block(false);
    if !c.err {
        c.emit(OP_HALT);
        c.st.vm_state = VM_RUNNING;
        1
    } else {
        0
    }
}

krx_entry!(page_entry);
