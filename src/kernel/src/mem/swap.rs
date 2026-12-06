//! Phase 4 Portable Mode A (`T1` RLE) & Mode B (`ParkedFrame`) Hibernation
//! and CRC-32 Deduplicated `/sys/swap.bin` Swap Ring (`kernel::mem::swap`).
//!
//! Zero heap allocation, exact power-of-two layouts (`16 B` `SwapPageHdr`,
//! `16 B` `SwapSlotMeta`, `32 B` `ParkedFrame`, `256 B` physical NOR pages),
//! and `0 B` Flash cost on firmware builds with `app_hibernation = false`.

use abi::SwapPageHdr;

/// Physical NOR flash page size in `/sys/swap.bin` (`2^8 = 256 B`).
pub const SWAP_PAGE_BYTES: usize = 256;
/// Usable payload bytes per physical swap page (`256 - 16 = 240 B`).
pub const SWAP_PAGE_PAYLOAD: usize = SWAP_PAGE_BYTES - core::mem::size_of::<SwapPageHdr>();
/// Default pre-allocated swap ring capacity (`64 KiB` = `256` pages of `256 B`).
pub const SWAP_RING_PAGES: u16 = 256;

/// 32-byte ($2^5$) Mode B parked execution frame for cooperative/preemptive hibernation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(C, align(4))]
pub struct ParkedFrame {
    pub r4: u32,
    pub r5: u32,
    pub r6: u32,
    pub r7: u32,
    pub sp: u32,
    pub lr: u32,
    pub pc: u32,
    pub pid: u8,
    pub flags: u8,
    pub pkg_crc16: u16,
}

const _: () = {
    assert!(core::mem::size_of::<ParkedFrame>() == 32);
    assert!(core::mem::align_of::<ParkedFrame>() == 4);
};

/// 16-byte ($2^4$) in-SRAM index entry for a hibernated process in `/sys/swap.bin`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(C, align(4))]
pub struct SwapSlotMeta {
    pub pid: u8,
    pub flags: u8,
    pub page_count: u8,
    pub valid: u8,
    pub page_base: u16,
    pub gen_id: u16,
    pub pkg_crc16: u16,
    pub raw_bytes: u16,
    pub content_crc32: u32,
}

const _: () = {
    assert!(core::mem::size_of::<SwapSlotMeta>() == 16);
    assert!(core::mem::align_of::<SwapSlotMeta>() == 4);
};

/// Mode A (`T1`) PackBits RLE encoder for compact SRAM/swap hibernation of sparse app state.
///
/// Returns `Some(encoded_len)` on success, or `None` if `dst` is too small.
pub fn pack_t1_rle(src: &[u8], dst: &mut [u8]) -> Option<usize> {
    let mut r = 0usize;
    let mut w = 0usize;
    while r < src.len() {
        let b = src[r];
        let mut run = 1usize;
        while r + run < src.len() && run < 128 && src[r + run] == b {
            run += 1;
        }
        if run >= 2 {
            if w + 2 > dst.len() {
                return None;
            }
            dst[w] = (257 - run) as u8;
            dst[w + 1] = b;
            w += 2;
            r += run;
        } else {
            let start = r;
            while r < src.len()
                && r - start < 128
                && !(r + 2 < src.len() && src[r] == src[r + 1] && src[r] == src[r + 2])
            {
                r += 1;
            }
            let lit = r - start;
            if w + 1 + lit > dst.len() {
                return None;
            }
            dst[w] = (lit - 1) as u8;
            w += 1;
            dst[w..w + lit].copy_from_slice(&src[start..r]);
            w += lit;
        }
    }
    Some(w)
}

/// Mode A (`T1`) PackBits RLE decoder restoring a hibernated state buffer.
#[inline]
pub fn unpack_t1_rle(src: &[u8], dst: &mut [u8]) -> usize {
    utils::codec::packbits_decompress_clamped(src, dst)
}

/// Compute CRC-32 over the 12-byte header prefix + `payload_len` bytes of a swap page.
fn compute_page_crc(page: &[u8; SWAP_PAGE_BYTES], payload_len: usize) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    crc = crypto::crc::CrcEngine::crc32_update(crc, &page[..12]);
    crc = crypto::crc::CrcEngine::crc32_update(crc, &page[16..16 + payload_len]);
    !crc
}

/// Encode a single 256-byte `/sys/swap.bin` physical page with `SwapPageHdr` and CRC-32.
pub fn encode_page(
    pid: u8,
    gen_id: u16,
    chunk_idx: u8,
    pkg_crc16: u16,
    flags: u8,
    payload: &[u8],
    out: &mut [u8; SWAP_PAGE_BYTES],
) -> Result<(), ()> {
    if payload.len() > SWAP_PAGE_PAYLOAD {
        return Err(());
    }
    out.fill(0xFF);
    let mut hdr = SwapPageHdr {
        ident: SwapPageHdr::IDENT,
        pid,
        flags,
        gen_id,
        chunk_idx,
        payload_len: payload.len() as u8,
        pkg_crc16,
        reserved: 0,
        page_crc32: 0,
    };
    let hdr_bytes =
        unsafe { core::slice::from_raw_parts(&hdr as *const SwapPageHdr as *const u8, 16) };
    out[..16].copy_from_slice(hdr_bytes);
    out[16..16 + payload.len()].copy_from_slice(payload);
    hdr.page_crc32 = compute_page_crc(out, payload.len());
    out[12..16].copy_from_slice(&hdr.page_crc32.to_le_bytes());
    Ok(())
}

/// Validate and decode a 256-byte physical swap page, returning its header and payload slice.
pub fn decode_page(raw: &[u8; SWAP_PAGE_BYTES]) -> Option<(SwapPageHdr, &[u8])> {
    if raw[0..2] != SwapPageHdr::IDENT {
        return None;
    }
    let mut hdr = core::mem::MaybeUninit::<SwapPageHdr>::uninit();
    unsafe {
        core::ptr::copy_nonoverlapping(raw.as_ptr(), hdr.as_mut_ptr() as *mut u8, 16);
    }
    let hdr = unsafe { hdr.assume_init() };
    let plen = hdr.payload_len as usize;
    if plen > SWAP_PAGE_PAYLOAD {
        return None;
    }
    if compute_page_crc(raw, plen) != hdr.page_crc32 {
        return None;
    }
    Some((hdr, &raw[16..16 + plen]))
}

/// CRC-32 deduplicated wear-leveled swap ring index for `/sys/swap.bin`.
pub struct SwapRing<const SLOTS: usize = 8> {
    slots: [SwapSlotMeta; SLOTS],
    next_page: u16,
    next_gen: u16,
    total_pages: u16,
}

impl<const SLOTS: usize> SwapRing<SLOTS> {
    pub const fn new(total_pages: u16) -> Self {
        Self {
            slots: [SwapSlotMeta {
                pid: 0,
                flags: 0,
                page_count: 0,
                valid: 0,
                page_base: 0,
                gen_id: 0,
                pkg_crc16: 0,
                raw_bytes: 0,
                content_crc32: 0,
            }; SLOTS],
            next_page: 0,
            next_gen: 1,
            total_pages,
        }
    }

    /// Look up the active hibernated metadata for `pid`.
    pub fn lookup(&self, pid: u8) -> Option<&SwapSlotMeta> {
        self.slots.iter().find(|s| s.valid != 0 && s.pid == pid)
    }

    /// Returns `false` if `pid` already has an identical `content_crc32` in `/sys/swap.bin`
    /// (allowing zero-wear CRC deduplication skip).
    pub fn needs_write(&self, pid: u8, pkg_crc16: u16, content_crc32: u32) -> bool {
        match self.lookup(pid) {
            Some(s) => s.pkg_crc16 != pkg_crc16 || s.content_crc32 != content_crc32,
            None => true,
        }
    }

    /// Reserve contiguous physical pages in the swap ring and return `(page_base, gen_id)`.
    pub fn allocate(&mut self, page_count: u8) -> Option<(u16, u16)> {
        let count = page_count as u16;
        if count == 0 || count > self.total_pages {
            return None;
        }
        if self.next_page + count > self.total_pages {
            self.next_page = 0;
        }
        let base = self.next_page;
        self.next_page += count;
        let gen_id = self.next_gen;
        self.next_gen = self.next_gen.wrapping_add(1).max(1);
        Some((base, gen_id))
    }

    /// Record a committed hibernation image for `pid`, evicting the oldest slot if full.
    pub fn commit(&mut self, meta: SwapSlotMeta) {
        if let Some(existing) = self
            .slots
            .iter_mut()
            .find(|s| s.valid != 0 && s.pid == meta.pid)
        {
            *existing = meta;
            return;
        }
        if let Some(empty) = self.slots.iter_mut().find(|s| s.valid == 0) {
            *empty = meta;
            return;
        }
        // Evict slot with lowest generation distance (oldest entry)
        let mut victim = 0usize;
        let mut oldest_age = 0u16;
        for (i, s) in self.slots.iter().enumerate() {
            let age = meta.gen_id.wrapping_sub(s.gen_id);
            if age >= oldest_age {
                oldest_age = age;
                victim = i;
            }
        }
        self.slots[victim] = meta;
    }

    /// Invalidate and release any swap metadata belonging to `pid`.
    pub fn evict(&mut self, pid: u8) -> bool {
        if let Some(s) = self.slots.iter_mut().find(|s| s.valid != 0 && s.pid == pid) {
            s.valid = 0;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t1_rle_roundtrips_sparse_and_dense_app_state() {
        let mut src = [0u8; 512];
        src[0..4].copy_from_slice(&[1, 2, 3, 4]);
        src[128..144].fill(0xA5);
        src[508..512].copy_from_slice(&[9, 8, 7, 6]);

        let mut packed = [0u8; 256];
        let plen = pack_t1_rle(&src, &mut packed).expect("sparse state must compress well");
        assert!(plen < 48, "expected high compression, got {plen} B");

        let mut restored = [0xFFu8; 512];
        assert_eq!(unpack_t1_rle(&packed[..plen], &mut restored), 512);
        assert_eq!(restored, src);
    }

    #[test]
    fn swap_page_codec_verifies_crc_and_rejects_corruption() {
        let payload = [0x5Au8; 120];
        let mut page = [0u8; SWAP_PAGE_BYTES];
        encode_page(
            3,
            42,
            0,
            0xBEEF,
            SwapPageHdr::FLAG_COMMIT_TAIL | SwapPageHdr::FLAG_STACK_PARKED,
            &payload,
            &mut page,
        )
        .unwrap();

        let (hdr, dec) = decode_page(&page).expect("valid page must decode");
        assert_eq!(hdr.pid, 3);
        assert_eq!(hdr.gen_id, 42);
        assert_eq!(hdr.pkg_crc16, 0xBEEF);
        assert_eq!(dec, &payload);

        // Single-bit flip in payload must fail CRC-32
        page[40] ^= 0x01;
        assert!(decode_page(&page).is_none());
    }

    #[test]
    fn swap_ring_dedups_unchanged_crc_and_wraps_cleanly() {
        let mut ring = SwapRing::<4>::new(16);
        assert!(ring.needs_write(2, 0x1234, 0xDEAD_BEEF));

        let (base, gen_id) = ring.allocate(6).unwrap();
        assert_eq!((base, gen_id), (0, 1));
        ring.commit(SwapSlotMeta {
            pid: 2,
            flags: SwapPageHdr::FLAG_COMMIT_TAIL,
            page_count: 6,
            valid: 1,
            page_base: base,
            gen_id,
            pkg_crc16: 0x1234,
            raw_bytes: 1200,
            content_crc32: 0xDEAD_BEEF,
        });

        // Identical CRC skips flash write (zero wear)
        assert!(!ring.needs_write(2, 0x1234, 0xDEAD_BEEF));
        // Mutated CRC requires write
        assert!(ring.needs_write(2, 0x1234, 0xCAFE_BABE));

        // Wrap-around check: 6 + 6 = 12, next 6 wraps to 0
        assert_eq!(ring.allocate(6), Some((6, 2)));
        assert_eq!(ring.allocate(6), Some((0, 3)));

        assert!(ring.evict(2));
        assert!(ring.lookup(2).is_none());
    }
}
