#![no_std]

//! KERN Silicon Calibration Subsystem
//!
//! Models the 512-byte packed factory calibration sector matching
//! Quansheng UV-K1 / UV-K5 EEPROM addresses 0x1E00..0x2000.
//!
//! Memory Geometry:
//! - 0x000..0x0BF (192 B): Squelch thresholds (2 banks x 96 B: UHF and VHF)
//! - 0x0C0..0x0CF ( 16 B): S-meter / RSSI thresholds (2 bands x 4 x u16: UHF and VHF)
//! - 0x0D0..0x13F (112 B): Per-band TX power PA bias (7 bands x 16 B)
//! - 0x140..0x14B ( 12 B): Battery ADC 6-point calibration curve
//! - 0x14C..0x14F (  4 B): Battery reserved padding
//! - 0x150..0x163 ( 20 B): VOX1 thresholds (10 x u16)
//! - 0x164..0x167 (  4 B): VOX1 reserved padding
//! - 0x168..0x17B ( 20 B): VOX0 thresholds (10 x u16)
//! - 0x17C..0x17F (  4 B): VOX0 reserved padding
//! - 0x180..0x184 (  5 B): Mic sensitivity gain dB (5 levels)
//! - 0x185..0x187 (  3 B): Mic sensitivity padding
//! - 0x188..0x18F (  8 B): Calibration Misc (XTAL trim, LNA/Mixer masks, Volume/DAC gains)
//! - 0x190..0x1FF (112 B): Reserved / Alignment padding to 512 bytes

/// Squelch parameter table for one frequency bank (96 bytes).
/// Contains 6 tables of 16 bytes for levels 0..9 (entries 10..15 reserved).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct SquelchBandTable {
    pub open_rssi: [u8; 16],
    pub close_rssi: [u8; 16],
    pub open_noise: [u8; 16],
    pub close_noise: [u8; 16],
    pub close_glitch: [u8; 16],
    pub open_glitch: [u8; 16],
}

/// Squelch thresholds for BK4819 / BK4829 silicon registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SquelchThresholds {
    pub open_rssi: u16,
    pub close_rssi: u16,
    pub open_noise: u16,
    pub close_noise: u16,
    pub open_glitch: u16,
    pub close_glitch: u16,
}

/// 16-byte TX power calibration record for a single frequency band.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct BandTxPower {
    pub low: [u8; 3],  // Lower, mid, upper frequency points for Low power
    pub mid: [u8; 3],  // Lower, mid, upper frequency points for Mid power
    pub high: [u8; 3], // Lower, mid, upper frequency points for High power
    pub _pad: [u8; 7],
}

impl BandTxPower {
    #[inline(always)]
    pub fn power_slice(&self, power_level: u8) -> [u8; 3] {
        match power_level {
            0 => self.low,
            1 => self.mid,
            _ => self.high,
        }
    }
}

/// Complete 512-byte naturally-aligned calibration layout.
#[derive(Debug, Clone, Copy)]
#[repr(C, align(4))]
pub struct CalibrationBlock {
    pub squelch_uhf: SquelchBandTable, // 0x000..0x05F (96 bytes)
    pub squelch_vhf: SquelchBandTable, // 0x060..0x0BF (96 bytes)
    pub rssi_uhf: [u16; 4],            // 0x0C0..0x0C7 (8 bytes)
    pub rssi_vhf: [u16; 4],            // 0x0C8..0x0CF (8 bytes)
    pub tx_power: [BandTxPower; 7],    // 0x0D0..0x13F (112 bytes)
    pub battery_curve: [u16; 6],       // 0x140..0x14B (12 bytes)
    pub _reserved_bat: [u8; 4],        // 0x14C..0x14F (4 bytes)
    pub vox1_thresholds: [u16; 10],    // 0x150..0x163 (20 bytes)
    pub _reserved_vox1: [u8; 4],       // 0x164..0x167 (4 bytes)
    pub vox0_thresholds: [u16; 10],    // 0x168..0x17B (20 bytes)
    pub _reserved_vox0: [u8; 4],       // 0x17C..0x17F (4 bytes)
    pub mic_sensitivity: [u8; 5],      // 0x180..0x184 (5 bytes)
    pub _reserved_mic: [u8; 3],        // 0x185..0x187 (3 bytes)
    pub xtal_freq_low: i16,            // 0x188..0x189 (2 bytes)
    pub lna_calib: u16,                // 0x18A..0x18B (2 bytes)
    pub mix_calib: u16,                // 0x18C..0x18D (2 bytes)
    pub volume_gain: u8,               // 0x18E (1 byte)
    pub dac_gain: u8,                  // 0x18F (1 byte)
    pub _reserved_end: [u8; 112],      // 0x190..0x1FF (112 bytes)
}

const _: () = {
    assert!(core::mem::size_of::<CalibrationBlock>() == 512);
    assert!(core::mem::offset_of!(CalibrationBlock, squelch_uhf) == 0x000);
    assert!(core::mem::offset_of!(CalibrationBlock, squelch_vhf) == 0x060);
    assert!(core::mem::offset_of!(CalibrationBlock, rssi_uhf) == 0x0C0);
    assert!(core::mem::offset_of!(CalibrationBlock, rssi_vhf) == 0x0C8);
    assert!(core::mem::offset_of!(CalibrationBlock, tx_power) == 0x0D0);
    assert!(core::mem::offset_of!(CalibrationBlock, battery_curve) == 0x140);
    assert!(core::mem::offset_of!(CalibrationBlock, vox1_thresholds) == 0x150);
    assert!(core::mem::offset_of!(CalibrationBlock, vox0_thresholds) == 0x168);
    assert!(core::mem::offset_of!(CalibrationBlock, mic_sensitivity) == 0x180);
    assert!(core::mem::offset_of!(CalibrationBlock, xtal_freq_low) == 0x188);
    assert!(core::mem::offset_of!(CalibrationBlock, lna_calib) == 0x18A);
    assert!(core::mem::offset_of!(CalibrationBlock, mix_calib) == 0x18C);
    assert!(core::mem::offset_of!(CalibrationBlock, volume_gain) == 0x18E);
    assert!(core::mem::offset_of!(CalibrationBlock, dac_gain) == 0x18F);
};

/// Frequency limits (lower, center, upper) in Hz for the 7 factory calibration bands.
pub const CALIB_BAND_LIMITS: [(u32, u32, u32); 7] = [
    (50_000_000, 63_000_000, 76_000_000),    // Band 0: 50 MHz
    (108_000_000, 122_500_000, 137_000_000), // Band 1: 108 MHz
    (137_000_000, 155_500_000, 174_000_000), // Band 2: 137 MHz (VHF)
    (174_000_000, 262_000_000, 350_000_000), // Band 3: 174 MHz
    (350_000_000, 375_000_000, 400_000_000), // Band 4: 350 MHz
    (400_000_000, 435_000_000, 470_000_000), // Band 5: 400 MHz (UHF)
    (470_000_000, 535_000_000, 600_000_000), // Band 6: 470 MHz
];

/// Identify calibration frequency band index (0..6) for a given frequency in Hz.
#[inline]
pub fn get_band_index(freq_hz: u32) -> usize {
    let mut band = 0;
    while band < 6 && freq_hz >= CALIB_BAND_LIMITS[band + 1].0 {
        band += 1;
    }
    band
}

fn lerp_u8(v0: u8, v1: u8, off: u32, span: u32) -> u8 {
    if span == 0 {
        return v0;
    }
    let diff = v1.abs_diff(v0) as u32;
    let delta = (diff * off) / span;
    if v1 >= v0 {
        (v0 as u32 + delta).min(255) as u8
    } else {
        v0.saturating_sub(delta as u8)
    }
}

/// Piecewise linear interpolation for TX power bias across band frequency limits.
pub fn calculate_tx_power(
    txp_low: u8,
    txp_mid: u8,
    txp_high: u8,
    lower: u32,
    middle: u32,
    upper: u32,
    freq: u32,
) -> u8 {
    if freq <= lower {
        return txp_low;
    }
    if freq >= upper {
        return txp_high;
    }
    if freq <= middle {
        lerp_u8(txp_low, txp_mid, freq - lower, middle - lower)
    } else {
        lerp_u8(txp_mid, txp_high, freq - middle, upper - middle)
    }
}

/// Piecewise linear interpolation across the 6 factory battery voltage points.
pub fn calculate_battery_percentage(raw_adc: u16, curve: &[u16; 6]) -> u8 {
    if raw_adc <= curve[0] {
        return 0;
    }
    if raw_adc >= curve[5] {
        return 100;
    }
    for i in 0..5 {
        let low_adc = curve[i];
        let high_adc = curve[i + 1];
        if raw_adc <= high_adc {
            let base = (i as u8) * 20;
            return lerp_u8(
                base,
                base + 20,
                raw_adc.saturating_sub(low_adc) as u32,
                high_adc.saturating_sub(low_adc) as u32,
            );
        }
    }
    100
}

/// Convert raw battery ADC reading to millivolts using the 7.60V baseline calibration constant.
#[inline(always)]
pub fn calculate_battery_mv(raw_adc: u16, calib_const: u16) -> u16 {
    let cal = if calib_const >= 1000 && calib_const <= 3500 {
        calib_const as u32
    } else {
        2227
    };
    ((raw_adc as u32 * 7600) / cal).clamp(0, 15000) as u16
}

/// Calibrationless battery millivolt calculation anchored to silicon `VREFINT` (`vdda_mv`).
/// Compensates automatically for LDO rail droop (`2400..=3600 mV`) even when `/sys/calib.dat` is blank.
#[inline]
pub fn calculate_battery_mv_vrefint(raw_adc: u16, vdda_mv: u16) -> u16 {
    if raw_adc == 0 {
        return 0;
    }
    let vdda = if (2400..=3600).contains(&vdda_mv) {
        vdda_mv as u32
    } else {
        3300
    };
    // 7600 mV @ 2227 counts @ 3300 mV VDDA => divider ratio 4.235 (exact integer 4235 / 4_095_000)
    let num = (raw_adc as u64) * (vdda as u64) * 4235 + 2_047_500;
    (num / 4_095_000).min(15_000) as u16
}

/// Single live BK4829 receiver noise-floor reading (`REG_67` RSSI, `REG_65` Noise, `REG_63` Glitch).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoiseFloorSample {
    pub rssi: u16,
    pub noise: u8,
    pub glitch: u8,
}

/// Failure reasons for autonomous noise-floor squelch self-calibration (`Auto-SQL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoSqlError {
    /// Fewer than 8 samples provided (insufficient statistical confidence).
    TooFewSamples,
    /// Active carrier or unstable fading signal detected (refuses to corrupt squelch).
    SignalPresent,
}

/// Result of autonomous noise-floor squelch & S-meter self-calibration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoSqlResult {
    pub squelch: SquelchBandTable,
    pub rssi_th: [u16; 4],
    pub floor_rssi: u16,
    pub floor_noise: u8,
    pub floor_glitch: u8,
}

fn insertion_sort<T: Ord + Copy>(slice: &mut [T]) {
    let mut i = 1;
    while i < slice.len() {
        let key = slice[i];
        let mut j = i;
        while j > 0 && slice[j - 1] > key {
            slice[j] = slice[j - 1];
            j -= 1;
        }
        slice[j] = key;
        i += 1;
    }
}

/// Autonomous noise-floor squelch & S-meter self-calibration (`Auto-SQL`).
///
/// Uses order-statistic (trimmed median / IQR) filtering over up to 32 live BK4829 samples so:
/// - Impulsive EMI spikes (up to ~25% of samples) are rejected cleanly.
/// - Strong carriers (`floor_rssi > 150`) or unstable fading signals (`IQR > 24`) are rejected
///   with `Err(AutoSqlError::SignalPresent)` so squelch is never corrupted on an active channel.
/// - Adapts automatically to both 2025 (~74 floor) and 2026 (+8 dB LNA, ~90 floor) PCB revisions.
pub fn calibrate_squelch_from_noise_floor(
    samples: &[NoiseFloorSample],
    default_open0: u8,
) -> Result<AutoSqlResult, AutoSqlError> {
    let n = samples.len().min(32);
    if n < 8 {
        return Err(AutoSqlError::TooFewSamples);
    }
    let mut rssi = [0u16; 32];
    let mut noise = [0u8; 32];
    let mut glitch = [0u8; 32];
    for i in 0..n {
        rssi[i] = samples[i].rssi.min(511);
        noise[i] = samples[i].noise;
        glitch[i] = samples[i].glitch;
    }
    insertion_sort(&mut rssi[..n]);
    insertion_sort(&mut noise[..n]);
    insertion_sort(&mut glitch[..n]);

    let p25 = rssi[n / 4];
    let p75 = rssi[(n * 3) / 4];
    // Reject active carrier or heavy fading (IQR > 12 dB or median > -85 dBm)
    let floor_rssi = rssi[(n * 3) / 8]; // robust lower-median (rejects upward EMI bursts)
    if p75.saturating_sub(p25) > 24 || floor_rssi > 150 {
        return Err(AutoSqlError::SignalPresent);
    }

    let floor_noise = noise[n / 2].clamp(12, 110);
    let floor_glitch = glitch[n / 2].clamp(4, 120);

    let mut sq = SquelchBandTable {
        open_rssi: [0xFF; 16],
        close_rssi: [0xFF; 16],
        open_noise: [0xFF; 16],
        close_noise: [0xFF; 16],
        close_glitch: [0xFF; 16],
        open_glitch: [0xFF; 16],
    };

    // Level 0 = squelch open
    sq.open_rssi[0] = default_open0;
    sq.close_rssi[0] = default_open0.saturating_sub(5);
    sq.open_noise[0] = 90;
    sq.close_noise[0] = 100;
    sq.open_glitch[0] = 90;
    sq.close_glitch[0] = 100;

    let base_rssi = floor_rssi.min(200) as u8;
    for lvl in 1..=9usize {
        let l = lvl as u8;
        // Monotonic +3 count (1.5 dB) per squelch step with guaranteed 3-count open/close hysteresis
        let open_r = base_rssi.saturating_add(4).saturating_add(l * 3).min(245);
        sq.open_rssi[lvl] = open_r;
        sq.close_rssi[lvl] = open_r.saturating_sub(3);

        // Lower noise/glitch threshold = stricter squelch; close threshold slightly higher for hysteresis
        let open_n = floor_noise.saturating_sub(l * 3).max(8);
        sq.open_noise[lvl] = open_n;
        sq.close_noise[lvl] = open_n.saturating_add(4).min(125);

        let open_g = floor_glitch.saturating_sub(l * 2).max(2);
        sq.open_glitch[lvl] = open_g;
        sq.close_glitch[lvl] = open_g.saturating_add(3).min(125);
    }

    let rssi_th = [
        floor_rssi.saturating_add(6),
        floor_rssi.saturating_add(22),
        floor_rssi.saturating_add(46),
        floor_rssi.saturating_add(76),
    ];

    Ok(AutoSqlResult {
        squelch: sq,
        rssi_th,
        floor_rssi,
        floor_noise,
        floor_glitch,
    })
}

pub const CALIB_REPAIR_UHF_SQL: u8 = 1 << 0;
pub const CALIB_REPAIR_VHF_SQL: u8 = 1 << 1;
pub const CALIB_REPAIR_TX_POWER: u8 = 1 << 2;
pub const CALIB_REPAIR_BATTERY: u8 = 1 << 3;
pub const CALIB_REPAIR_XTAL: u8 = 1 << 4;
pub const CALIB_REPAIR_AUDIO: u8 = 1 << 5;

/// Safe maximum BK4829 REG_36 PA bias (conservative ceiling protecting 2026 higher-gain PA stages).
pub const SAFE_TX_PA_BIAS_MAX: u8 = 175;

fn sanitize_squelch_bank(bank: &mut SquelchBandTable, default_open0: u8) -> bool {
    // Detect real-world corruption seen on 3/9 K1/K5v3/K6 factory dumps where `0x000..0x00B`
    // was clobbered with battery ADC words (e.g. `FA 08 FC 08...`), causing inverted or non-monotonic RSSI.
    let mut bad = bank.open_rssi[0] > 0x60;
    for i in 1..=9 {
        if bank.open_rssi[i] == 0xFF
            || bank.open_rssi[i] < bank.close_rssi[i]
            || (i > 1 && bank.open_rssi[i] < bank.open_rssi[i - 1])
        {
            bad = true;
            break;
        }
    }
    if !bad {
        return false;
    }
    bank.open_rssi[0] = default_open0;
    for i in 1..=9 {
        let base = if bank.close_rssi[i] < 0xF0 {
            bank.close_rssi[i]
        } else {
            0x50u8.saturating_add((i as u8) * 2)
        };
        bank.open_rssi[i] = base.saturating_add(3);
    }
    true
}

impl CalibrationBlock {
    pub const SIZE: usize = core::mem::size_of::<Self>();

    /// Safe zero-copy transmutation from a 512-byte slice.
    #[inline(always)]
    pub fn from_bytes(bytes: &[u8; 512]) -> &Self {
        unsafe { &*(bytes.as_ptr() as *const Self) }
    }

    /// Safe zero-copy mutable view of a 512-byte staging buffer.
    #[inline(always)]
    pub fn from_bytes_mut(bytes: &mut [u8; 512]) -> &mut Self {
        unsafe { &mut *(bytes.as_mut_ptr() as *mut Self) }
    }

    /// OpenRTX-inspired hardware-safety sanitizer: detects and repairs corrupted or erased
    /// factory calibration fields in-place before loading into `ActiveCalib`.
    /// Returns a `CALIB_REPAIR_*` bitmask (0 = factory block was completely clean).
    pub fn sanitize_in_place(&mut self) -> u8 {
        let mut repaired = 0u8;

        if sanitize_squelch_bank(&mut self.squelch_uhf, 0x0A) {
            repaired |= CALIB_REPAIR_UHF_SQL;
        }
        if sanitize_squelch_bank(&mut self.squelch_vhf, 0x32) {
            repaired |= CALIB_REPAIR_VHF_SQL;
        }

        // PA bias safety clamp: erased 0xFF or runaway values can overdrive 2026 higher-gain PAs
        let mut tx_bad = false;
        for band in &mut self.tx_power {
            for (arr, fallback) in [
                (&mut band.low, 50u8),
                (&mut band.mid, 100u8),
                (&mut band.high, 120u8),
            ] {
                for v in arr.iter_mut() {
                    if *v == 0xFF || *v == 0 {
                        *v = fallback;
                        tx_bad = true;
                    } else if *v > SAFE_TX_PA_BIAS_MAX {
                        *v = SAFE_TX_PA_BIAS_MAX;
                        tx_bad = true;
                    }
                }
            }
        }
        if tx_bad {
            repaired |= CALIB_REPAIR_TX_POWER;
        }

        // Battery 6-point curve monotonicity & bounds check (1000..=3500 ADC counts)
        let mut bat_bad = self.battery_curve[0] < 1000 || self.battery_curve[5] > 3500;
        for i in 0..5 {
            if self.battery_curve[i] >= self.battery_curve[i + 1] {
                bat_bad = true;
                break;
            }
        }
        if bat_bad {
            self.battery_curve = [1438, 2037, 2124, 2210, 2298, 2600];
            repaired |= CALIB_REPAIR_BATTERY;
        }

        // Erased 0xFFFF (-1) or out-of-range XTAL trim -> neutral 0
        if self.xtal_freq_low == -1 || self.xtal_freq_low.abs() > 100 {
            self.xtal_freq_low = 0;
            repaired |= CALIB_REPAIR_XTAL;
        }

        if self.volume_gain >= 64 || self.dac_gain > 15 {
            if self.volume_gain >= 64 {
                self.volume_gain = 55;
            }
            if self.dac_gain > 15 {
                self.dac_gain = 14;
            }
            repaired |= CALIB_REPAIR_AUDIO;
        }

        repaired
    }

    /// Extract calibrated squelch thresholds for a given frequency and squelch level (0..9).
    pub fn get_squelch_thresholds(&self, freq_hz: u32, level: u8) -> SquelchThresholds {
        if level == 0 {
            return SquelchThresholds {
                open_rssi: 0,
                close_rssi: 0,
                open_noise: 127,
                close_noise: 127,
                open_glitch: 255,
                close_glitch: 255,
            };
        }

        let idx = (level.min(9)) as usize;
        let table = if freq_hz < 174_000_000 {
            &self.squelch_vhf
        } else {
            &self.squelch_uhf
        };
        SquelchThresholds {
            open_rssi: table.open_rssi[idx] as u16,
            close_rssi: table.close_rssi[idx] as u16,
            open_noise: table.open_noise[idx] as u16,
            close_noise: table.close_noise[idx] as u16,
            close_glitch: table.close_glitch[idx] as u16,
            open_glitch: table.open_glitch[idx] as u16,
        }
    }

    /// Calculate calibrated TX power PA bias value for REG_36.
    pub fn get_tx_power_bias(&self, freq_hz: u32, power_level: u8) -> u8 {
        let band = get_band_index(freq_hz);
        let (lower, middle, upper) = CALIB_BAND_LIMITS[band];
        let txp_band = self.tx_power[band];
        let txp = txp_band.power_slice(power_level);
        calculate_tx_power(txp[0], txp[1], txp[2], lower, middle, upper, freq_hz)
    }

    /// Retrieve the 4-level RSSI thresholds for S-meter evaluation.
    pub fn get_rssi_thresholds(&self, freq_hz: u32) -> [u16; 4] {
        if freq_hz < 174_000_000 {
            self.rssi_vhf
        } else {
            self.rssi_uhf
        }
    }

    /// Evaluate S-meter signal level (0..4) based on calibrated RSSI thresholds.
    pub fn get_s_meter_level(&self, freq_hz: u32, raw_rssi: u16) -> u8 {
        let th = self.get_rssi_thresholds(freq_hz);
        if raw_rssi >= th[3] {
            4
        } else if raw_rssi >= th[2] {
            3
        } else if raw_rssi >= th[1] {
            2
        } else if raw_rssi >= th[0] {
            1
        } else {
            0
        }
    }

    /// Convert raw register 0x67 RSSI count into calibrated dBm using a 4-point RSSI table.
    pub fn rssi_to_dbm_with_table(th: [u16; 4], raw: u16) -> i16 {
        if th[0] == 0 || th[3] == 0 || th[3] <= th[0] {
            return (raw >> 1) as i16 - 160;
        }
        if raw <= th[0] {
            let diff = th[0].saturating_sub(raw);
            return -123 - (diff >> 1) as i16;
        }
        if raw >= th[3] {
            let diff = raw.saturating_sub(th[3]);
            return (-73 + (diff >> 1) as i16).min(-10);
        }
        const DBM_POINTS: [i16; 4] = [-123, -107, -83, -73];
        for i in 0..3 {
            if raw <= th[i + 1] {
                let span = th[i + 1].saturating_sub(th[i]) as u32;
                let offset = raw.saturating_sub(th[i]) as u32;
                let delta_dbm = (DBM_POINTS[i + 1] - DBM_POINTS[i]) as u8;
                return DBM_POINTS[i] + lerp_u8(0, delta_dbm, offset, span) as i16;
            }
        }
        -73
    }

    /// Convert raw register 0x67 RSSI count into calibrated dBm using 4-point calibration curve.
    #[inline(always)]
    pub fn raw_rssi_to_dbm(&self, freq_hz: u32, raw: u16) -> i16 {
        Self::rssi_to_dbm_with_table(self.get_rssi_thresholds(freq_hz), raw)
    }

    /// Battery calibration baseline constant at 7.60V (word 3).
    #[inline(always)]
    pub fn battery_calib_const(&self) -> u16 {
        self.battery_curve[3]
    }

    /// Battery voltage in millivolts calculated from raw ADC.
    #[inline(always)]
    pub fn battery_mv(&self, raw_adc: u16) -> u16 {
        calculate_battery_mv(raw_adc, self.battery_calib_const())
    }

    /// Battery remaining percentage (0..100) using 6-point curve interpolation.
    #[inline(always)]
    pub fn battery_percentage(&self, raw_adc: u16) -> u8 {
        let curve = self.battery_curve;
        calculate_battery_percentage(raw_adc, &curve)
    }

    /// Get calibrated VOX thresholds (VOX0 close threshold, VOX1 open threshold) for levels 1..10.
    pub fn get_vox_thresholds(&self, level: u8) -> (u16, u16) {
        if level == 0 {
            return (0, 0);
        }
        let idx = (level - 1).min(9) as usize;
        let v0 = self.vox0_thresholds[idx];
        let v1 = self.vox1_thresholds[idx];
        if v0 != 0 && v1 != 0 {
            (v0, v1)
        } else {
            match level {
                1 => (800, 850),
                2 => (700, 750),
                3 => (600, 650),
                4 => (500, 550),
                5 => (400, 450),
                6 => (300, 350),
                7 => (220, 260),
                8 => (150, 180),
                9 => (100, 120),
                _ => (50, 70),
            }
        }
    }

    /// Get calibrated microphone gain in dB for levels 0..4 (or 1..5).
    pub fn get_mic_gain_db(&self, level: u8) -> u8 {
        let idx = level.min(4) as usize;
        self.mic_sensitivity[idx]
    }

    #[inline(always)]
    pub fn xtal_freq_low(&self) -> i16 {
        self.xtal_freq_low
    }

    #[inline(always)]
    pub fn lna_calib(&self) -> u16 {
        self.lna_calib & 0x01FF
    }

    #[inline(always)]
    pub fn mix_calib(&self) -> u16 {
        self.mix_calib & 0x01FF
    }

    #[inline(always)]
    pub fn volume_gain(&self) -> u8 {
        if self.volume_gain < 64 {
            self.volume_gain
        } else {
            58
        }
    }

    #[inline(always)]
    pub fn dac_gain(&self) -> u8 {
        self.dac_gain.min(15)
    }
}

pub const ACTIVE_CALIB_VALID: u8 = 1 << 0;
pub const ACTIVE_CALIB_BOUND: u8 = 1 << 1;

/// 64-byte (`2^6`) active-band runtime calibration cache resident in SRAM.
///
/// Replaces keeping the full 512-byte `/sys/calib.dat` permanently in RAM (`-448 B` SRAM).
/// Reloaded from `/sys/calib.dat` via `KERNEL_IO_SCRATCH` on boot, band crossing, or commit.
#[derive(Debug, Clone, Copy)]
#[repr(C, align(4))]
pub struct ActiveCalib {
    // ── Hot 1-byte scalars & tables (0..26: 1-insn Thumb-1 ldrb/strb #imm5) ──
    pub flags: u8,               // 0 (1 B: ACTIVE_CALIB_VALID | ACTIVE_CALIB_BOUND)
    pub band_idx: u8,            // 1 (1 B)
    pub squelch_lvl: u8,         // 2 (1 B)
    pub vox_lvl: u8,             // 3 (1 B)
    pub volume_gain: u8,         // 4 (1 B)
    pub dac_gain: u8,            // 5 (1 B)
    pub sql_open_rssi: u8,       // 6 (1 B)
    pub sql_close_rssi: u8,      // 7 (1 B)
    pub sql_open_noise: u8,      // 8 (1 B)
    pub sql_close_noise: u8,     // 9 (1 B)
    pub sql_open_glitch: u8,     // 10 (1 B)
    pub sql_close_glitch: u8,    // 11 (1 B)
    pub mic_gain_table: [u8; 5], // 12..17 (5 B)
    pub tx_power: [[u8; 3]; 3],  // 17..26 (9 B: low/mid/high 3-point PA bias for active band)
    // ── 2-byte scalars & tables (26..56: 1-insn Thumb-1 ldrh/strh #imm5) ────
    pub xtal_trim: i16,          // 26..28 (2 B)
    pub lna_calib: u16,          // 28..30 (2 B)
    pub mix_calib: u16,          // 30..32 (2 B)
    pub vox_open: u16,           // 32..34 (2 B)
    pub vox_close: u16,          // 34..36 (2 B)
    pub rssi_th: [u16; 4],       // 36..44 (8 B)
    pub battery_curve: [u16; 6], // 44..56 (12 B)
    pub _pad: [u8; 8],           // 56..64 (8 B)
}

const _: () = {
    assert!(core::mem::size_of::<ActiveCalib>() == 64);
    assert!(core::mem::align_of::<ActiveCalib>() == 4);
};

impl ActiveCalib {
    pub const fn empty() -> Self {
        Self {
            battery_curve: [1438, 2050, 2138, 2227, 2314, 2600],
            rssi_th: [110, 120, 130, 140],
            vox_open: 0,
            vox_close: 0,
            xtal_trim: 0,
            lna_calib: 0,
            mix_calib: 0,
            sql_open_rssi: 0,
            sql_close_rssi: 0,
            sql_open_noise: 127,
            sql_close_noise: 127,
            sql_open_glitch: 255,
            sql_close_glitch: 255,
            tx_power: [[50, 50, 50], [100, 100, 100], [140, 140, 140]],
            mic_gain_table: [8, 14, 19, 24, 30],
            volume_gain: 55,
            dac_gain: 14,
            band_idx: 2,
            squelch_lvl: 3,
            vox_lvl: 0,
            flags: 0,
            _pad: [0; 8],
        }
    }

    /// Populate this 64-byte active cache from a transient 512-byte `CalibrationBlock`.
    pub fn load_from_block(
        &mut self,
        block: &CalibrationBlock,
        freq_hz: u32,
        squelch_lvl: u8,
        vox_lvl: u8,
        bound: bool,
    ) {
        let band = get_band_index(freq_hz);
        let sq = block.get_squelch_thresholds(freq_hz, squelch_lvl);
        let (v0, v1) = block.get_vox_thresholds(vox_lvl);
        let tp = block.tx_power[band];
        self.battery_curve = block.battery_curve;
        self.rssi_th = block.get_rssi_thresholds(freq_hz);
        self.vox_close = v0;
        self.vox_open = v1;
        self.xtal_trim = block.xtal_freq_low();
        self.lna_calib = block.lna_calib();
        self.mix_calib = block.mix_calib();
        self.sql_open_rssi = sq.open_rssi as u8;
        self.sql_close_rssi = sq.close_rssi as u8;
        self.sql_open_noise = sq.open_noise as u8;
        self.sql_close_noise = sq.close_noise as u8;
        self.sql_open_glitch = sq.open_glitch as u8;
        self.sql_close_glitch = sq.close_glitch as u8;
        self.tx_power = [tp.low, tp.mid, tp.high];
        self.mic_gain_table = block.mic_sensitivity;
        self.volume_gain = block.volume_gain();
        self.dac_gain = block.dac_gain();
        self.band_idx = band as u8;
        self.squelch_lvl = squelch_lvl.min(9);
        self.vox_lvl = vox_lvl.min(10);
        self.flags = ACTIVE_CALIB_VALID | if bound { ACTIVE_CALIB_BOUND } else { 0 };
    }

    #[inline(always)]
    pub const fn is_valid(&self) -> bool {
        (self.flags & ACTIVE_CALIB_VALID) != 0
    }

    #[inline(always)]
    pub const fn is_device_bound(&self) -> bool {
        (self.flags & ACTIVE_CALIB_BOUND) != 0
    }

    #[inline(always)]
    pub const fn battery_calib_const(&self) -> u16 {
        self.battery_curve[3]
    }

    #[inline(always)]
    pub const fn battery_curve(&self) -> [u16; 6] {
        self.battery_curve
    }

    #[inline(always)]
    pub const fn xtal_freq_low(&self) -> i16 {
        self.xtal_trim
    }

    #[inline(always)]
    pub const fn volume_gain(&self) -> u8 {
        if self.volume_gain < 64 {
            self.volume_gain
        } else {
            58
        }
    }

    #[inline(always)]
    pub const fn dac_gain(&self) -> u8 {
        if self.dac_gain <= 15 {
            self.dac_gain
        } else {
            15
        }
    }

    #[inline(always)]
    pub const fn mic_gain_db(&self, level: u8) -> u8 {
        let idx = if level < 5 { level as usize } else { 4 };
        self.mic_gain_table[idx]
    }

    pub fn squelch_thresholds(&self, level: u8) -> SquelchThresholds {
        if level == 0 {
            return SquelchThresholds {
                open_rssi: 0,
                close_rssi: 0,
                open_noise: 127,
                close_noise: 127,
                open_glitch: 255,
                close_glitch: 255,
            };
        }
        if level == self.squelch_lvl && self.is_valid() {
            return SquelchThresholds {
                open_rssi: self.sql_open_rssi as u16,
                close_rssi: self.sql_close_rssi as u16,
                open_noise: self.sql_open_noise as u16,
                close_noise: self.sql_close_noise as u16,
                open_glitch: self.sql_open_glitch as u16,
                close_glitch: self.sql_close_glitch as u16,
            };
        }
        // Fallback linear curve when level differs from cached level.
        let lvl = level.min(9) as u16;
        let open_rssi = 70 + lvl * 10;
        SquelchThresholds {
            open_rssi,
            close_rssi: open_rssi.saturating_sub(6),
            open_noise: 65u16.saturating_sub(lvl * 4),
            close_noise: 75u16.saturating_sub(lvl * 4),
            open_glitch: 40u16.saturating_sub(lvl * 3),
            close_glitch: 55u16.saturating_sub(lvl * 3),
        }
    }

    pub fn tx_power_bias(&self, freq_hz: u32, power_level: u8) -> u8 {
        let band = (self.band_idx as usize).min(6);
        let (lower, middle, upper) = CALIB_BAND_LIMITS[band];
        let p = (power_level as usize).min(2);
        let txp = self.tx_power[p];
        calculate_tx_power(txp[0], txp[1], txp[2], lower, middle, upper, freq_hz)
    }

    #[inline(always)]
    pub fn raw_rssi_to_dbm(&self, raw: u16) -> i16 {
        CalibrationBlock::rssi_to_dbm_with_table(self.rssi_th, raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calibration_block_size() {
        assert_eq!(core::mem::size_of::<CalibrationBlock>(), 512);
        assert_eq!(core::mem::size_of::<SquelchBandTable>(), 96);
        assert_eq!(core::mem::size_of::<BandTxPower>(), 16);
    }

    #[test]
    fn test_battery_percentage_interpolation() {
        let curve = [1438, 2050, 2138, 2227, 2314, 2600];
        assert_eq!(calculate_battery_percentage(1400, &curve), 0);
        assert_eq!(calculate_battery_percentage(1438, &curve), 0);
        assert_eq!(calculate_battery_percentage(2050, &curve), 20);
        assert_eq!(calculate_battery_percentage(2227, &curve), 60);
        assert_eq!(calculate_battery_percentage(2600, &curve), 100);
        assert_eq!(calculate_battery_percentage(2700, &curve), 100);
    }

    #[test]
    fn test_tx_power_interpolation() {
        // Band 2: 137..174 MHz, lower 137M, mid 155.5M, upper 174M
        let bias = calculate_tx_power(
            50,
            75,
            100,
            137_000_000,
            155_500_000,
            174_000_000,
            137_000_000,
        );
        assert_eq!(bias, 50);
        let bias = calculate_tx_power(
            50,
            75,
            100,
            137_000_000,
            155_500_000,
            174_000_000,
            155_500_000,
        );
        assert_eq!(bias, 75);
        let bias = calculate_tx_power(
            50,
            75,
            100,
            137_000_000,
            155_500_000,
            174_000_000,
            174_000_000,
        );
        assert_eq!(bias, 100);
    }

    #[test]
    fn test_rssi_and_vox_calibration() {
        let mut cal: CalibrationBlock = unsafe { core::mem::zeroed() };
        cal.rssi_vhf = [50, 100, 150, 200];
        cal.vox0_thresholds[0] = 780;
        cal.vox1_thresholds[0] = 820;

        assert_eq!(cal.get_vox_thresholds(1), (780, 820));
        assert_eq!(cal.get_vox_thresholds(2), (700, 750)); // fallback

        // Below point 0
        assert_eq!(cal.raw_rssi_to_dbm(144_000_000, 40), -128);
        // At point 0
        assert_eq!(cal.raw_rssi_to_dbm(144_000_000, 50), -123);
        // At point 1
        assert_eq!(cal.raw_rssi_to_dbm(144_000_000, 100), -107);
        // Midpoint between 0 and 1
        assert_eq!(cal.raw_rssi_to_dbm(144_000_000, 75), -115);
        // At point 3
        assert_eq!(cal.raw_rssi_to_dbm(144_000_000, 200), -73);
    }

    #[test]
    fn test_non_monotonic_and_flat_curves_do_not_underflow() {
        let non_mono_battery = [1400, 2200, 1800, 2300, 2400, 2600];
        assert_eq!(calculate_battery_percentage(1900, &non_mono_battery), 12);
        let flat_battery = [1400, 2000, 2000, 2000, 2400, 2600];
        assert_eq!(calculate_battery_percentage(2200, &flat_battery), 70);

        let mut cal: CalibrationBlock = unsafe { core::mem::zeroed() };
        cal.rssi_vhf = [50, 140, 100, 200];
        assert_eq!(cal.raw_rssi_to_dbm(144_000_000, 110), -113);
        cal.rssi_vhf = [50, 100, 100, 200];
        assert_eq!(cal.raw_rssi_to_dbm(144_000_000, 150), -78);
    }

    #[test]
    fn test_sanitize_repairs_corrupted_uhf_sql_and_erased_fields() {
        // 1. Real-world QK1825100500011.dat corruption: 0x000..0x00B clobbered with battery ADC words
        let mut raw = [0xFFu8; 512];
        let mut cal = *CalibrationBlock::from_bytes(&raw);
        cal.squelch_uhf.open_rssi[..12].copy_from_slice(&[
            0xFA, 0x08, 0xFC, 0x08, 0x4C, 0x08, 0xA0, 0x08, 0xFA, 0x08, 0x28, 0x0A,
        ]);
        cal.squelch_uhf.close_rssi[..10]
            .copy_from_slice(&[0x05, 0x50, 0x52, 0x54, 0x56, 0x58, 0x5A, 0x5C, 0x5F, 0x62]);
        cal.squelch_vhf.open_rssi[..10]
            .copy_from_slice(&[0x32, 0x58, 0x5B, 0x5E, 0x60, 0x63, 0x65, 0x67, 0x69, 0x6B]);
        cal.squelch_vhf.close_rssi[..10]
            .copy_from_slice(&[0x28, 0x55, 0x58, 0x5B, 0x5D, 0x60, 0x62, 0x64, 0x66, 0x68]);
        cal.battery_curve = [1438, 2037, 2124, 2210, 2298, 2600];
        cal.xtal_freq_low = -1; // erased 0xFFFF as seen on QK1026040008535.dat
        cal.volume_gain = 55;
        cal.dac_gain = 14;

        let mask = cal.sanitize_in_place();
        assert_ne!(mask & CALIB_REPAIR_UHF_SQL, 0);
        assert_eq!(
            mask & CALIB_REPAIR_VHF_SQL,
            0,
            "intact VHF squelch must not be modified"
        );
        assert_ne!(
            mask & CALIB_REPAIR_TX_POWER,
            0,
            "erased 0xFF TX PA bias must be clamped"
        );
        assert_ne!(
            mask & CALIB_REPAIR_XTAL,
            0,
            "erased -1 XTAL must reset to 0"
        );
        assert_eq!(cal.xtal_freq_low, 0);
        // UHF squelch-open reconstructed cleanly from intact close_rssi + 3
        let sq = cal.get_squelch_thresholds(433_500_000, 3);
        assert_eq!(sq.close_rssi, 0x54);
        assert_eq!(sq.open_rssi, 0x57);
        // Safe PA bias ceiling protects 2026 higher-gain PA stages
        assert!(cal.get_tx_power_bias(433_500_000, 2) <= SAFE_TX_PA_BIAS_MAX);

        // 2. Completely blank 0xFF calibration block repairs all subsystems safely
        raw.fill(0xFF);
        let blank = CalibrationBlock::from_bytes_mut(&mut raw);
        let blank_mask = blank.sanitize_in_place();
        assert_eq!(
            blank_mask,
            CALIB_REPAIR_UHF_SQL
                | CALIB_REPAIR_VHF_SQL
                | CALIB_REPAIR_TX_POWER
                | CALIB_REPAIR_BATTERY
                | CALIB_REPAIR_XTAL
                | CALIB_REPAIR_AUDIO
        );
        assert_eq!(blank.battery_curve[3], 2210);
        assert_eq!(blank.volume_gain, 55);
        assert_eq!(blank.dac_gain, 14);
    }

    #[test]
    fn test_vrefint_calibrationless_battery_and_auto_sql_self_calibration() {
        // 1. Calibrationless VREFINT-anchored battery voltage compensates for LDO rail droop
        assert_eq!(calculate_battery_mv_vrefint(2227, 3300), 7600);
        let under_droop = calculate_battery_mv_vrefint(2371, 3100);
        assert!(
            (7595..=7605).contains(&under_droop),
            "expected ~7600 mV, got {under_droop}"
        );
        assert_eq!(calculate_battery_mv_vrefint(0, 3300), 0);

        // 2. Auto-SQL adapts cleanly to both 2025 (~74 floor) and 2026 (+8 dB LNA, ~90 floor) boards
        //    AND rejects 3 huge impulsive EMI spikes out of 16 readings
        let mut samples_2025 = [NoiseFloorSample {
            rssi: 74,
            noise: 48,
            glitch: 22,
        }; 16];
        samples_2025[2].rssi = 230; // EMI spike
        samples_2025[9].rssi = 210; // EMI spike
        samples_2025[14].rssi = 240; // EMI spike
        let res25 = calibrate_squelch_from_noise_floor(&samples_2025, 0x0A).unwrap();
        assert_eq!(res25.floor_rssi, 74);
        assert_eq!(res25.squelch.open_rssi[1], 81);
        assert_eq!(res25.squelch.close_rssi[1], 78);
        assert_eq!(res25.squelch.open_rssi[9], 105);
        assert_eq!(res25.squelch.close_rssi[9], 102);

        let samples_2026 = [NoiseFloorSample {
            rssi: 90,
            noise: 46,
            glitch: 20,
        }; 16];
        let res26 = calibrate_squelch_from_noise_floor(&samples_2026, 0x0A).unwrap();
        assert_eq!(res26.floor_rssi, 90);
        assert_eq!(res26.squelch.open_rssi[1], 97);
        assert_eq!(res26.squelch.open_rssi[9], 121);
        assert!(res26.squelch.open_rssi[5] > res25.squelch.open_rssi[5]);

        // 3. Refuses to calibrate on an active strong carrier or fading signal
        let carrier = [NoiseFloorSample {
            rssi: 180,
            noise: 10,
            glitch: 4,
        }; 16];
        assert_eq!(
            calibrate_squelch_from_noise_floor(&carrier, 0x0A),
            Err(AutoSqlError::SignalPresent)
        );
        let mut fading = [NoiseFloorSample {
            rssi: 70,
            noise: 45,
            glitch: 20,
        }; 16];
        for s in fading.iter_mut().skip(8) {
            s.rssi = 115;
        }
        assert_eq!(
            calibrate_squelch_from_noise_floor(&fading, 0x0A),
            Err(AutoSqlError::SignalPresent)
        );
        assert_eq!(
            calibrate_squelch_from_noise_floor(&samples_2026[..4], 0x0A),
            Err(AutoSqlError::TooFewSamples)
        );
    }
}
