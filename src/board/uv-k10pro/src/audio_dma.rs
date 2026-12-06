//! `PY32F071` Bidirectional `DMA1` Baseband Audio (`TIM6`/`TIM7` `24→12 kHz` Decimation).
//!
//! Pure configuration & 2× decimation DSP helper for `UV-K10 Pro` (`PB1` `ADC1_IN9` `APRS_AF`
//! buffered discriminator tap + `DAC1`/`PA4` TX modulator), costing `0 B` on `UV-K1` builds.

/// Default `TIM6` capture rate (`24,000 Hz`, 2× oversampled for `12,000 Hz` baseband).
pub const CAPTURE_RATE_HZ: u32 = 24_000;
/// Decimated baseband audio rate (`12,000 Hz` for AFSK/DTMF/voice DSP).
pub const BASEBAND_RATE_HZ: u32 = 12_000;
/// Ping-pong half-buffer length in `u16` ADC samples (`64` samples @ 24 kHz = `2.67 ms` per IRQ).
pub const DMA_HALF_SAMPLES: usize = 64;

/// Timer prescaler/reload pair computed for exact `TIM6`/`TIM7` TRGO pacing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimerPace {
    pub psc: u16,
    pub arr: u16,
}

impl TimerPace {
    /// Compute exact `(PSC, ARR)` for `sysclk_hz` targeting `rate_hz` (`TIMx_CLK / ((PSC+1)*(ARR+1))`).
    pub const fn for_rate(sysclk_hz: u32, rate_hz: u32) -> Self {
        if rate_hz == 0 || sysclk_hz <= rate_hz {
            return Self { psc: 0, arr: 1 };
        }
        let ticks = sysclk_hz / rate_hz;
        let psc = if ticks > 65_536 {
            (ticks / 65_536) as u16
        } else {
            0
        };
        let div = (psc as u32) + 1;
        let arr = (ticks / div).saturating_sub(1);
        Self {
            psc,
            arr: arr as u16,
        }
    }
}

/// 2× boxcar decimation (`24 kHz` 12-bit unsigned ADC -> `12 kHz` signed `i16` DC-centered PCM).
///
/// Writes `src.len() / 2` samples into `dst`, returning the number of decimated samples written.
pub fn decimate_2x_u12_to_i16(src: &[u16], dst: &mut [i16]) -> usize {
    let pairs = (src.len() >> 1).min(dst.len());
    let mut i = 0usize;
    while i < pairs {
        let s0 = (src[i << 1] & 0x0FFF) as i32;
        let s1 = (src[(i << 1) + 1] & 0x0FFF) as i32;
        // Average two 12-bit samples (0..4095) and center around 2048 -> signed 16-bit (-32768..32752)
        let avg = (s0 + s1) >> 1;
        dst[i] = ((avg - 2048) << 4) as i16;
        i += 1;
    }
    pairs
}

/// 2× linear upsampler (`12 kHz` signed `i16` baseband -> `24 kHz` 12-bit unsigned `DAC1` samples).
///
/// Writes `2 * n` samples into `dst` (where `n = min(src.len(), dst.len() / 2)`), updating
/// `prev_sample` for seamless ping-pong DMA half-buffer continuity.
pub fn upsample_2x_i16_to_u12(src: &[i16], prev_sample: &mut i16, dst: &mut [u16]) -> usize {
    let n = src.len().min(dst.len() >> 1);
    let mut prev = *prev_sample as i32;
    let mut i = 0usize;
    while i < n {
        let cur = src[i] as i32;
        let mid = (prev + cur) >> 1;
        dst[i << 1] = ((mid >> 4) + 2048).clamp(0, 4095) as u16;
        dst[(i << 1) + 1] = ((cur >> 4) + 2048).clamp(0, 4095) as u16;
        prev = cur;
        i += 1;
    }
    *prev_sample = prev as i16;
    n << 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tim6_pace_at_48mhz_and_72mhz_is_exact() {
        let p48 = TimerPace::for_rate(48_000_000, CAPTURE_RATE_HZ);
        assert_eq!(p48, TimerPace { psc: 0, arr: 1999 });
        let p72 = TimerPace::for_rate(72_000_000, CAPTURE_RATE_HZ);
        assert_eq!(p72, TimerPace { psc: 0, arr: 2999 });
    }

    #[test]
    fn decimate_2x_centers_midscale_and_clips_rails() {
        let src = [2048u16, 2048, 0, 0, 4095, 4095];
        let mut dst = [0i16; 3];
        assert_eq!(decimate_2x_u12_to_i16(&src, &mut dst), 3);
        assert_eq!(dst[0], 0);
        assert_eq!(dst[1], -32768);
        assert_eq!(dst[2], 32752);
    }

    #[test]
    fn upsample_2x_interpolates_midpoints_and_preserves_continuity() {
        let mut prev = 0i16;
        let src = [16_384i16, 32_767, -32_768];
        let mut dst = [0u16; 6];
        assert_eq!(upsample_2x_i16_to_u12(&src, &mut prev, &mut dst), 6);
        assert_eq!(dst[0], 2560); // mid(0, 16384) = 8192 -> 2048 + 512
        assert_eq!(dst[1], 3072); // 16384 -> 2048 + 1024
        assert_eq!(dst[3], 4095); // +rail
        assert_eq!(dst[5], 0); // -rail
        assert_eq!(prev, -32_768);
    }
}
