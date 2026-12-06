//! Physical RF Transceiver Power Sequencing & TR Switching Contract.
//!
//! Provides bare-metal safe sequencing for switching transceiver hardware between
//! reception and transmission states, preventing RF transient clicks, harmonic splatter,
//! and hot-switching front-end PIN diodes.

/// Operational physical transceiver RF transmit state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransceiverTxState {
    #[default]
    IdleRx,
    PreTxMute,
    PaRampingUp,
    ActiveTransmit,
    PostTxTail,
    PaRampingDown,
}

/// Granular physical contract for transceiver transmit power sequencing and TR switching.
pub trait RfPowerSequencer {
    /// Safe pre-transmission preparation:
    /// - Mutes receiver audio path
    /// - Disables subaudible squelch tones during data setup
    /// - Asserts TX RF front-end switch and clears RX switch
    /// - Sets initial idle bias before PA activation
    fn tx_prepare(&mut self);

    /// Soft-start S-curve PA power ramping up to desired bias level.
    fn tx_ramp_up(&mut self, target_power_level: u8);

    /// Unmutes TX modulation path and begins active RF transmission (voice mic by default).
    fn tx_unmute(&mut self);

    /// Unmutes TX modulation path selecting voice mic (`false`) or internal DDS/FSK (`true`).
    fn tx_unmute_source(&mut self, _tone_or_data: bool) {
        self.tx_unmute();
    }

    /// Mutes TX modulation path while maintaining carrier tail.
    fn tx_mute(&mut self);

    /// Soft-start S-curve PA power ramp down to zero bias.
    fn tx_ramp_down(&mut self);

    /// Complete post-transmission teardown:
    /// - Disables PA switch and restores RX front-end switch
    /// - Re-enables receiver audio filtering and squelch
    fn tx_conclude(&mut self);

    /// Current physical sequencer state.
    fn tx_state(&self) -> TransceiverTxState;
}

/// Adaptive radio polling cadence governor (Overhaul Plan §3 C2).
///
/// Runs at `10 ms` only during active TX, scanning, STE/carrier activity, or the
/// `250 ms` post-carrier hang window; relaxes to `50 ms` in idle RX (5× fewer RF
/// bus transactions) and `200 ms` in battery-save standby (20× fewer).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadioPollGovernor {
    hang_until_ms: u32,
    hang_armed: bool,
}

impl Default for RadioPollGovernor {
    fn default() -> Self {
        Self::new()
    }
}

impl RadioPollGovernor {
    pub const FAST_MS: u16 = 10;
    pub const IDLE_RX_MS: u16 = 50;
    pub const BATTERY_SAVE_MS: u16 = 200;
    pub const CARRIER_HANG_MS: u32 = 250;

    pub const fn new() -> Self {
        Self {
            hang_until_ms: 0,
            hang_armed: false,
        }
    }

    /// Compute the next radio poll interval (ms) from current RF activity and monotonic `now_ms`.
    pub fn next_interval_ms(
        &mut self,
        now_ms: u32,
        is_tx: bool,
        is_scanning: bool,
        carrier_or_ste_active: bool,
        battery_save: bool,
    ) -> u16 {
        if is_tx || is_scanning || carrier_or_ste_active {
            self.hang_until_ms = now_ms.wrapping_add(Self::CARRIER_HANG_MS);
            self.hang_armed = true;
            return Self::FAST_MS;
        }
        if self.hang_armed {
            if (now_ms.wrapping_sub(self.hang_until_ms) as i32) < 0 {
                return Self::FAST_MS;
            }
            self.hang_armed = false;
        }
        if battery_save {
            Self::BATTERY_SAVE_MS
        } else {
            Self::IDLE_RX_MS
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radio_poll_governor_adapts_cadence_with_carrier_hang() {
        let mut gov = RadioPollGovernor::new();
        assert_eq!(gov.next_interval_ms(0, false, false, false, false), 50);
        assert_eq!(gov.next_interval_ms(50, false, false, false, true), 200);

        // Carrier opens -> instant 10 ms fast cadence
        assert_eq!(gov.next_interval_ms(100, false, false, true, true), 10);
        // Carrier drops -> stays at 10 ms during 250 ms hang window
        assert_eq!(gov.next_interval_ms(200, false, false, false, false), 10);
        assert_eq!(gov.next_interval_ms(340, false, false, false, false), 10);
        // Past 350 ms -> relaxes cleanly to 50 ms idle RX (or 200 ms battery save)
        assert_eq!(gov.next_interval_ms(350, false, false, false, false), 50);
        assert_eq!(gov.next_interval_ms(400, false, false, false, true), 200);
    }
}
