//! Radio transceiver bus abstraction.

/// Low-level register access to the BK4819/BK4829 radio IC.
pub trait RadioBus {
    /// Read a 16-bit register value.
    fn read_reg(&mut self, addr: u8) -> u16;
    /// Write a 16-bit register value.
    fn write_reg(&mut self, addr: u8, val: u16);
}

/// Pipelined Burst RSSI Sweep Hardware Trait.
pub trait RfBurstSweep {
    fn burst_sweep(&mut self, start_hz: u32, step_hz: u32, out_rssi: &mut [i16]) -> usize;
}

/// Cycle-accurate Symbol Modulation Hardware Trait.
pub trait RfSymbolModulator {
    fn emit_symbol_stream(&mut self, freq_words: &[u16], durations_us: &[u16]) -> Result<(), ()>;
}

/// Zero-cost physical RF chain index (elided on single-chain Tiny boards).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[repr(transparent)]
pub struct ChainId(pub u8);

/// Typed RF hardware / bus error (replaces silent zero / `()` failures).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RfError {
    BusFault = 1,
    Timeout = 2,
    Unsupported = 3,
    OutOfRange = 4,
    SafetyBlocked = 5,
    Busy = 6,
}

/// High-level RF silicon role for multi-chip band routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RfBackendKind {
    Transceiver = 0,
    BroadcastFm = 1,
    WidebandHf = 2,
    DigitalBaseband = 3,
}

/// Board-level RF transmit safety & hardware emergency cutoff contract (Blueprint Rev 2 §D).
///
/// Implementations must document whether `emergency_tx_off` is an independent hardware
/// PA-enable pin or depends on the transceiver serial bus.
pub trait BoardSafety {
    fn tx_inhibit_asserted(&self) -> bool;
    fn ptt_pressed(&self) -> bool;
    fn emergency_tx_off(&mut self);
    fn is_hardware_tx_off(&self) -> bool;
}
