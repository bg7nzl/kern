//! Zero-Cost Multi-Chip RF `BandRouter` (`kernel::service::radio::router`).
//!
//! Routes `(freq_hz, mode_bit, want_tx)` across `N` installed RF frontends
//! (e.g. `N = 1` single-chip Tiny boards with zero overhead, or `N = 3` on
//! `UV-K10 Pro` with primary transceiver + broadcast WFM + HF/SSB receiver).

/// Zero-cost physical RF chain index (elided on single-chain Tiny boards).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[repr(transparent)]
pub struct ChainId(pub u8);

/// High-level RF silicon role for multi-chip band routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RfBackendKind {
    Transceiver = 0,
    BroadcastFm = 1,
    WidebandHf = 2,
    DigitalBaseband = 3,
}

/// Typed RF routing / hardware error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RfRouteError {
    OutOfRange = 1,
    SafetyBlocked = 2,
}

/// Mode capability bitflags for declarative band routing.
pub mod route_mode {
    pub const FM: u8 = 1 << 0;
    pub const NFM: u8 = 1 << 1;
    pub const AM: u8 = 1 << 2;
    pub const SSB: u8 = 1 << 3;
    pub const CW: u8 = 1 << 4;
    pub const WFM: u8 = 1 << 5;
    pub const FSK: u8 = 1 << 6;
}

/// 16-byte ($2^4$) declarative RF backend band descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, align(4))]
pub struct BandRoute {
    pub min_hz: u32,
    pub max_hz: u32,
    pub chain: ChainId,
    pub kind: RfBackendKind,
    pub mode_mask: u8,
    pub flags: u8,
    pub priority: u8,
    pub _reserved: [u8; 3],
}

const _: () = {
    assert!(core::mem::size_of::<BandRoute>() == 16);
    assert!(core::mem::align_of::<BandRoute>() == 4);
};

impl BandRoute {
    pub const FLAG_CAN_TX: u8 = 1 << 0;
    pub const FLAG_HALF_DUPLEX: u8 = 1 << 1;

    pub const fn new(
        chain: ChainId,
        kind: RfBackendKind,
        min_hz: u32,
        max_hz: u32,
        mode_mask: u8,
        can_tx: bool,
        priority: u8,
    ) -> Self {
        Self {
            min_hz,
            max_hz,
            chain,
            kind,
            mode_mask,
            flags: if can_tx {
                Self::FLAG_CAN_TX | Self::FLAG_HALF_DUPLEX
            } else {
                Self::FLAG_HALF_DUPLEX
            },
            priority,
            _reserved: [0; 3],
        }
    }

    #[inline(always)]
    pub const fn can_tx(&self) -> bool {
        (self.flags & Self::FLAG_CAN_TX) != 0
    }

    #[inline(always)]
    pub const fn matches(&self, freq_hz: u32, mode_bit: u8, want_tx: bool) -> bool {
        freq_hz >= self.min_hz
            && freq_hz <= self.max_hz
            && (self.mode_mask & mode_bit) != 0
            && (!want_tx || self.can_tx())
    }
}

/// Compile-time sized RF band router (`const N` eliminates loops on single-chain boards).
#[derive(Debug, Clone, Copy)]
pub struct BandRouter<const N: usize> {
    routes: [BandRoute; N],
}

impl<const N: usize> BandRouter<N> {
    pub const fn new(routes: [BandRoute; N]) -> Self {
        Self { routes }
    }

    /// Select the highest-priority RF backend supporting `(freq_hz, mode_bit, want_tx)`.
    pub const fn resolve(
        &self,
        freq_hz: u32,
        mode_bit: u8,
        want_tx: bool,
    ) -> Result<BandRoute, RfRouteError> {
        let mut best: Option<BandRoute> = None;
        let mut i = 0usize;
        while i < N {
            let r = self.routes[i];
            if r.matches(freq_hz, mode_bit, want_tx) {
                match best {
                    None => best = Some(r),
                    Some(cur) if r.priority > cur.priority => best = Some(r),
                    _ => {}
                }
            }
            i += 1;
        }
        match best {
            Some(r) => Ok(r),
            None => Err(if want_tx {
                RfRouteError::SafetyBlocked
            } else {
                RfRouteError::OutOfRange
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_chip_band_router_selects_hf_wfm_and_vhf_uhf_cleanly() {
        let router = BandRouter::new([
            // Chain 0: Primary VHF/UHF transceiver (18..1300 MHz)
            BandRoute::new(
                ChainId(0),
                RfBackendKind::Transceiver,
                18_000_000,
                1_300_000_000,
                route_mode::FM | route_mode::NFM | route_mode::AM | route_mode::FSK,
                true,
                10,
            ),
            // Chain 1: Dedicated Broadcast WFM receiver (64..108 MHz, RX-only)
            BandRoute::new(
                ChainId(1),
                RfBackendKind::BroadcastFm,
                64_000_000,
                108_000_000,
                route_mode::WFM,
                false,
                20,
            ),
            // Chain 2: Dedicated HF/SSB world receiver (150 kHz..30 MHz, RX-only, higher prio on HF)
            BandRoute::new(
                ChainId(2),
                RfBackendKind::WidebandHf,
                150_000,
                30_000_000,
                route_mode::AM | route_mode::SSB | route_mode::CW,
                false,
                30,
            ),
        ]);

        // 7.074 MHz USB -> HF receiver (Chain 2)
        let hf = router.resolve(7_074_000, route_mode::SSB, false).unwrap();
        assert_eq!(hf.chain, ChainId(2));
        // TX on RX-only HF receiver -> SafetyBlocked
        assert_eq!(
            router.resolve(7_074_000, route_mode::SSB, true),
            Err(RfRouteError::SafetyBlocked)
        );
        // 98.5 MHz WFM -> Broadcast FM receiver (Chain 1)
        let wfm = router.resolve(98_500_000, route_mode::WFM, false).unwrap();
        assert_eq!(wfm.chain, ChainId(1));
        // 145.500 MHz FM TX -> Primary transceiver (Chain 0)
        let vhf = router.resolve(145_500_000, route_mode::FM, true).unwrap();
        assert_eq!(vhf.chain, ChainId(0));
    }
}
