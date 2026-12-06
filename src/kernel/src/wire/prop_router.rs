//! Unified Property & Stream Dispatch Helpers (`kernel::wire::prop_router`).
//!
//! Single source of truth for `abi::prop` (`0x00..=0xFE`) range/writability validation
//! and batch RigWire `CH_CONTROL` property get/set so `kern_call` and RigWire share
//! one policy path, plus zero-copy `CH_STREAM` channel FourCCs (`DISP`, `AUDI`, `SPEC`).

use super::cursor::WireCursor;
use abi::Status;

/// Zero-copy `CH_STREAM` FourCC identifiers (Overhaul Plan §8).
pub mod stream_id {
    /// Dirty-tile delta framebuffer stream (`8×4` `32×8 px` tiles).
    pub const DISP: [u8; 4] = *b"DISP";
    /// Baseband `24→12 kHz` DMA audio / AF-tap stream.
    pub const AUDI: [u8; 4] = *b"AUDI";
    /// Hardware RSSI wideband sweep / waterfall stream.
    pub const SPEC: [u8; 4] = *b"SPEC";
}

/// 8-byte ($2^3$) naturally-aligned dirty-tile delta frame header for `STREAM::DISP`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, align(4))]
pub struct DispDeltaHeader {
    /// 32-bit `Canvas::dirty_tiles()` bitmask (`8` pages × `4` 32 px columns).
    pub tile_mask: u32,
    /// Monotonic frame sequence number.
    pub frame_seq: u16,
    /// Bit 0: `1` = full keyframe, `0` = delta tiles only; bits 1..7 reserved.
    pub flags: u8,
    /// Pixel format (`0` = Mono1, `1` = Gray2, `2` = Rgb565).
    pub format: u8,
}

const _: () = {
    assert!(core::mem::size_of::<DispDeltaHeader>() == 8);
    assert!(core::mem::align_of::<DispDeltaHeader>() == 4);
};

/// Single trait unifying KRX `Op::PropGet`/`Op::PropSet` and RigWire `CH_CONTROL` property RPC.
pub trait PropHost {
    fn prop_get(&self, id: u8) -> Result<u32, Status>;
    fn prop_set(&mut self, id: u8, value: u32) -> Result<(), Status>;
}

/// Validate `value` against `abi::prop` metadata before dispatching to `host.prop_set`.
pub fn validated_prop_set<H: PropHost>(host: &mut H, id: u8, value: u32) -> Result<(), Status> {
    if id >= 0xC0 {
        return Err(Status::PermissionDenied);
    }
    if let Some((min, max, _step)) = abi::prop::lookup_bounds(id) {
        if value < min as u32 || value > max as u32 {
            return Err(Status::InvalidArg);
        }
    }
    host.prop_set(id, value)
}

/// Batch-read `ids` from `host` and serialize `[count: u8, (id: u8, val: u32)*]` into `out`.
pub fn encode_prop_batch<H: PropHost>(
    host: &H,
    ids: &[u8],
    out: &mut WireCursor<'_>,
) -> Result<usize, Status> {
    let n = ids.len().min(32);
    out.put(&[n as u8]);
    for &id in &ids[..n] {
        let val = host.prop_get(id)?;
        out.put(&[id]);
        out.put(&val.to_le_bytes());
    }
    Ok(out.pos)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockPropHost {
        vals: [u32; 256],
    }

    impl PropHost for MockPropHost {
        fn prop_get(&self, id: u8) -> Result<u32, Status> {
            Ok(self.vals[id as usize])
        }
        fn prop_set(&mut self, id: u8, value: u32) -> Result<(), Status> {
            self.vals[id as usize] = value;
            Ok(())
        }
    }

    #[test]
    fn validated_prop_set_rejects_readonly_and_out_of_range() {
        let mut host = MockPropHost { vals: [0; 256] };
        // Live telemetry range (0xC0..=0xFE) is read-only
        assert_eq!(
            validated_prop_set(&mut host, 0xC0, 50),
            Err(Status::PermissionDenied)
        );
        // Valid writable property within bounds succeeds
        assert_eq!(
            validated_prop_set(&mut host, abi::prop::BACKLIGHT_MAX, 5),
            Ok(())
        );
        assert_eq!(host.prop_get(abi::prop::BACKLIGHT_MAX), Ok(5));
        // Out-of-bounds value is rejected
        assert_eq!(
            validated_prop_set(&mut host, abi::prop::BACKLIGHT_MAX, 999),
            Err(Status::InvalidArg)
        );
    }

    #[test]
    fn encode_prop_batch_serializes_id_value_pairs() {
        let mut host = MockPropHost { vals: [0; 256] };
        host.vals[abi::prop::BACKLIGHT_MAX as usize] = 7;
        host.vals[0xC0] = 84;

        let mut raw = [0u8; 32];
        let mut cur = WireCursor::new(&[], &mut raw, 32);
        let written =
            encode_prop_batch(&host, &[abi::prop::BACKLIGHT_MAX, 0xC0], &mut cur).unwrap();
        assert_eq!(written, 1 + 2 * 5);
        assert_eq!(raw[0], 2);
        assert_eq!(raw[1], abi::prop::BACKLIGHT_MAX);
        assert_eq!(u32::from_le_bytes([raw[2], raw[3], raw[4], raw[5]]), 7);
        assert_eq!(raw[6], 0xC0);
        assert_eq!(u32::from_le_bytes([raw[7], raw[8], raw[9], raw[10]]), 84);
    }
}
