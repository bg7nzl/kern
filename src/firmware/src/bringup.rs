//! K10 Pro bring-up harness (`--features bringup`).
//!
//! Every peripheral driver is constructed and initialized here. The LCD is the
//! primary status display: a list of tests with `--` / `OK` / `!!` and a short
//! result. Keys: UP/DOWN select, MENU/OK run, EXIT run all. USART1 commands are
//! still accepted as a fallback, but nothing depends on a serial console.
//!
//! USART1 letters: h help, r BK4829, f BK1080, s Si4732, g GNSS, m flash,
//! l LCD, k keypad, b battery, a audio, u USB, i info, t clock, Y resync.

use core::fmt::Write as _;

use crypto::crc::CrcEngine;
use heapless::String;
use py32_hal as hal;
use py32_hal::flash::InternalFlash;
use py32_hal::gpio::Pin;
use py32_hal::rtc::{DateTime, RealTimeClock};
use py32_pac::flash as pflash;
#[cfg(feature = "ft8")]
use py32_pac::{adc as padc, dma as pdma};

use crate::hardware::SystemHardware;
use drivers::bk1080::Bk1080;
use drivers::gnss::NmeaParser;
use drivers::py25q16::Py25q16FlashDriver;
use drivers::si4732::{Si4732, Si4732Bus, Si4732Mode};
use drivers::st7565::St7565;
use gfx::assets::fonts::tomthumb::FONT;
use gfx::text::{draw_str, draw_str_align, draw_str_max_x, Align};
use gfx::Color;
#[cfg(feature = "ft8")]
use drivers::bk4829::{AfType, FilterBw};
#[cfg(feature = "ft8")]
use kernel::service::radio::{ModulationMode, RfAudioPath, RfModulation, RfSquelch};
#[cfg(feature = "ft8")]
use py32_hal::audio_dma;
#[cfg(feature = "ft8")]
use uft8::{StreamHit, StreamReceiver};
#[cfg(feature = "ft8")]
use utils::units::Frequency;
use kernel::event::KeyCode;
#[cfg(not(feature = "ft8"))]
use kernel::event::KeyState;

const CONSOLE_BAUD: u32 = 115_200;
const GNSS_BAUD: u32 = 9_600;

/// Earliest plausible UTC time (2024-01-01 00:00:00) for a valid RTC value.
const RTC_VALID_MIN: u32 = 757_382_400;

const ITEMS: usize = 10;
const VISIBLE: usize = 7;
const ITEM_NAMES: [&str; ITEMS] = [
    "BK4829", "BK1080", "SI4732", "GNSS", "FLASH", "LCD", "KEYPAD", "BATT", "AUDIO", "USB",
];

fn say(s: &str) {
    let _ = hal::uart::write_line(s);
}

fn say_fmt(args: core::fmt::Arguments<'_>) {
    let mut s: String<96> = String::new();
    let _ = s.write_fmt(args);
    let _ = hal::uart::write_line(s.as_str());
}

macro_rules! sayln {
    ($($arg:tt)*) => {
        $crate::bringup::say_fmt(format_args!($($arg)*))
    };
}

// ── Small result model ──────────────────────────────────────────────────────

struct Outcome {
    ok: bool,
    text: String<28>,
}

impl Outcome {
    fn new(ok: bool, args: core::fmt::Arguments<'_>) -> Self {
        let mut text = String::new();
        let _ = text.write_fmt(args);
        Self { ok, text }
    }
}

macro_rules! outcome {
    ($ok:expr, $($arg:tt)*) => {
        Outcome::new($ok, format_args!($($arg)*))
    };
}

struct Row {
    ok: Option<bool>,
    text: String<28>,
}

impl Row {
    const fn new() -> Self {
        Self {
            ok: None,
            text: String::new(),
        }
    }
}

struct Ui {
    selected: usize,
    top: usize,
    rows: [Row; ITEMS],
    clock: String<32>,
}

impl Ui {
    fn new() -> Self {
        Self {
            selected: 0,
            top: 0,
            rows: core::array::from_fn(|_| Row::new()),
            clock: String::new(),
        }
    }

    fn set(&mut self, idx: usize, outcome: Outcome) {
        self.rows[idx].ok = Some(outcome.ok);
        self.rows[idx].text = outcome.text;
    }

    fn move_by(&mut self, delta: i16) {
        let n = ITEMS as i16;
        let mut next = self.selected as i16 + delta;
        if next < 0 {
            next = n - 1;
        } else if next >= n {
            next = 0;
        }
        self.selected = next as usize;
        if self.selected < self.top {
            self.top = self.selected;
        } else if self.selected >= self.top + VISIBLE {
            self.top = self.selected + 1 - VISIBLE;
        }
    }

    fn render(&mut self, lcd: &mut St7565<bsp::LcdBus>) {
        let canvas = crate::system_canvas();
        canvas.clear();

        draw_str_align(
            canvas,
            64,
            6,
            self.clock.as_str(),
            &FONT,
            Color::Fill,
            Align::Center,
        );
        draw_str(canvas, 0, 12, "UP/DN OK=run EXIT=all", &FONT, Color::Fill);

        for slot in 0..VISIBLE {
            let idx = self.top + slot;
            if idx >= ITEMS {
                break;
            }
            let y = 20 + (slot as i16) * 6;
            let selected = idx == self.selected;
            if selected {
                canvas.fill_rect(0, (y - 5) as u8, 128, 6, Color::Fill);
            }
            let color = if selected { Color::Clear } else { Color::Fill };
            let mark = match self.rows[idx].ok {
                None => "--",
                Some(true) => "OK",
                Some(false) => "!!",
            };
            let mut line: String<40> = String::new();
            let _ = write!(
                line,
                "{} {} {}",
                mark,
                ITEM_NAMES[idx],
                self.rows[idx].text.as_str()
            );
            draw_str(canvas, 1, y, line.as_str(), &FONT, color);
        }

        let mut page: String<16> = String::new();
        let _ = write!(
            page,
            "{}/{}",
            self.top / VISIBLE + 1,
            (ITEMS + VISIBLE - 1) / VISIBLE
        );
        draw_str(canvas, 104, 63, page.as_str(), &FONT, Color::Fill);

        canvas.mark_all_dirty();
        lcd.blit(canvas);
    }

    /// Repaint only the top-row clock; the dirty-span blitter touches just page 0.
    fn render_clock(&mut self, lcd: &mut St7565<bsp::LcdBus>) {
        let canvas = crate::system_canvas();
        canvas.fill_rect(0, 0, 128, 8, Color::Clear);
        draw_str_align(
            canvas,
            64,
            6,
            self.clock.as_str(),
            &FONT,
            Color::Fill,
            Align::Center,
        );
        lcd.blit(canvas);
    }
}

// ── Si4732 I2C bus ──────────────────────────────────────────────────────────

struct Si4732I2c {
    bus: hal::i2c::BitbangI2c<Pin, Pin>,
}

impl Si4732I2c {
    fn new() -> Self {
        Self {
            bus: hal::i2c::BitbangI2c::new(bsp::pins::FM_SCL, bsp::pins::FM_SDA),
        }
    }
}

impl Si4732Bus for Si4732I2c {
    fn i2c_write(&mut self, addr: u8, data: &[u8]) -> Result<(), ()> {
        use embedded_hal::i2c::I2c;
        self.bus.write(addr, data).map_err(|_| ())
    }

    fn i2c_read(&mut self, addr: u8, dst: &mut [u8]) -> Result<(), ()> {
        use embedded_hal::i2c::I2c;
        self.bus.read(addr, dst).map_err(|_| ())
    }

    fn delay_ms(&mut self, ms: u32) {
        hal::delay::delay_ms(ms);
    }
}

// ── USB self-update ────────────────────────────────────────────────────────

const APP_BASE: u32 = 0x0800_2000;
const FLASH_TOP: u32 = 0x0802_0000;
/// Largest image accepted by the staging path. The running application and the
/// staged copy are both below this span, so the two never overlap.
const MAX_STAGE_SPAN: u32 = 0xF000;
const UPLOAD_PAGE: usize = 256;

struct UploadState {
    active: bool,
    verified: bool,
    len: u32,
    span: u32,
    stage: u32,
    crc: u32,
    expected: u32,
    written: u32,
    fill: usize,
    page: [u8; UPLOAD_PAGE],
}

impl UploadState {
    const fn new() -> Self {
        Self {
            active: false,
            verified: false,
            len: 0,
            span: 0,
            stage: 0,
            crc: 0xFFFF_FFFF,
            expected: 0,
            written: 0,
            fill: 0,
            page: [0u8; UPLOAD_PAGE],
        }
    }
}

fn parse_upload_header(line: &str) -> Option<(u32, u32)> {
    let mut parts = line.split_whitespace();
    if !parts.next()?.eq_ignore_ascii_case("UPLOAD") {
        return None;
    }
    let len = u32::from_str_radix(parts.next()?, 10).ok()?;
    let crc = u32::from_str_radix(parts.next()?, 16).ok()?;
    Some((len, crc))
}

// ── FT8 receive ────────────────────────────────────────────────────────────

#[cfg(feature = "ft8")]
#[cfg_attr(target_os = "none", unsafe(link_section = ".uninit"))]
static mut FT8_RX: core::mem::MaybeUninit<StreamReceiver> = core::mem::MaybeUninit::uninit();

#[cfg(feature = "ft8")]
fn ft8_rx() -> &'static mut StreamReceiver {
    unsafe { &mut *core::ptr::addr_of_mut!(FT8_RX).cast::<StreamReceiver>() }
}

#[cfg(feature = "ft8")]
struct Ft8Line {
    text: String<32>,
    snr: i8,
    freq: u16,
}

#[cfg(feature = "ft8")]
struct Ft8State {
    started: bool,
    slot: u32,
    lines: heapless::Vec<Ft8Line, 5>,
    dirty: bool,
    peak: u16,
    samples: u32,
}

#[cfg(feature = "ft8")]
impl Ft8State {
    const fn new() -> Self {
        Self {
            started: false,
            slot: 0,
            lines: heapless::Vec::new(),
            dirty: false,
            peak: 0,
            samples: 0,
        }
    }
}

// ── Harness ─────────────────────────────────────────────────────────────────

struct Harness {
    hw: &'static mut SystemHardware<'static>,
    fm: Bk1080<hal::i2c::BitbangI2c<Pin, Pin>, bsp::BspDelay>,
    si: Si4732<Si4732I2c>,
    gnss: NmeaParser,
    adc: hal::adc::Adc,
    ui: Ui,
    usb_line: String<40>,
    upload: UploadState,
    gps_sync: bool,
    last_clock_ms: u32,
    last_gnss_seq: u8,
    #[cfg(feature = "ft8")]
    ft8: Ft8State,
}

impl Harness {
    fn new(hw: &'static mut SystemHardware<'static>) -> Self {
        Self {
            hw,
            fm: Bk1080::new(
                hal::i2c::BitbangI2c::new(bsp::pins::FM_SCL, bsp::pins::FM_SDA),
                bsp::BspDelay,
            ),
            si: Si4732::new(Si4732I2c::new()),
            gnss: NmeaParser::new(),
            adc: hal::adc::Adc::init(),
            ui: Ui::new(),
            usb_line: String::new(),
            upload: UploadState::new(),
            gps_sync: false,
            last_clock_ms: 0,
            last_gnss_seq: 0,
            #[cfg(feature = "ft8")]
            ft8: Ft8State::new(),
        }
    }

    fn boot(&mut self) {
        self.hw.lcd.init();
        self.hw.backlight.init();
        self.hw.backlight.set_mode(drivers::backlight::BacklightMode::On);
        self.hw.backlight.wake();
        self.hw.key_scanner.configure(500);
        self.hw.audio.init();
        #[cfg(not(feature = "ft8"))]
        {
            self.hw.audio.enable();
            self.hw.audio.set_volume(5);
        }

        #[cfg(feature = "usb")]
        {
            self.hw.usb.update_device_identity("UV-K10 Pro", "KERN");
            self.hw.usb.init();
        }

        // BK4829 first: it also establishes the GPIO shadow used by the GNSS mux.
        let _ = self.hw.radio.chip_mut().init();

        let radio = self.cmd_radio();
        self.ui.set(0, radio);
        let flash = self.cmd_flash();
        self.ui.set(4, flash);
        let batt = self.cmd_battery();
        self.ui.set(7, batt);
        let usb = self.cmd_usb();
        self.ui.set(9, usb);

        let need_gps = RealTimeClock::get_seconds() < RTC_VALID_MIN;
        if need_gps {
            RealTimeClock::init();
        }
        self.sync_clock_text();
        #[cfg(not(feature = "ft8"))]
        self.redraw();
        #[cfg(feature = "ft8")]
        {
            self.refresh_clock(true);
            self.render_ft8_lines();
        }
        if need_gps {
            self.start_gps_sync();
        }
    }

    fn redraw(&mut self) {
        let (ui, hw) = (&mut self.ui, &mut self.hw);
        ui.render(&mut hw.lcd);
    }

    // ── RTC & GNSS time ─────────────────────────────────────────────────────

    fn clock_text(&self) -> String<32> {
        let mut text: String<32> = String::new();
        let (secs, tenths) = RealTimeClock::get_seconds_and_tenths();
        if secs >= RTC_VALID_MIN {
            let dt = DateTime::from_seconds(secs);
            let _ = write!(
                text,
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{} UTC",
                dt.year, dt.month, dt.day, dt.hour, dt.min, dt.sec, tenths
            );
        } else {
            let _ = text.push_str("NO TIME");
        }
        text
    }

    fn sync_clock_text(&mut self) {
        self.ui.clock = self.clock_text();
    }

    fn refresh_clock(&mut self, force: bool) {
        let text = self.clock_text();
        if force || text != self.ui.clock {
            self.ui.clock = text;
            self.ui.render_clock(&mut self.hw.lcd);
        }
    }

    /// Enable the GNSS LDO/mux and listen for UTC date/time without requiring a fix.
    fn start_gps_sync(&mut self) {
        if self.gps_sync {
            return;
        }
        say("RTC invalid: enabling GNSS time sync");
        self.hw.radio.chip_mut().set_gpio_pin(6, true);
        bsp::Board::uart_set_baud(GNSS_BAUD);
        while bsp::Board::uart_try_read_byte().is_some() {}
        self.gnss = NmeaParser::new();
        self.last_gnss_seq = 0;
        self.gps_sync = true;
    }

    fn stop_gps(&mut self) {
        while bsp::Board::uart_try_read_byte().is_some() {}
        self.hw.radio.chip_mut().set_gpio_pin(6, false);
        bsp::Board::uart_set_baud(CONSOLE_BAUD);
        while bsp::Board::uart_try_read_byte().is_some() {}
        self.gps_sync = false;
        say("GNSS UTC acquired: GPS off");
    }

    fn gps_poll(&mut self) {
        while let Some(b) = bsp::Board::uart_try_read_byte() {
            self.gnss.push_byte(b);
        }
        if self.gnss.time_seq != self.last_gnss_seq {
            self.last_gnss_seq = self.gnss.time_seq;
            self.try_sync_time();
        }
    }

    fn try_sync_time(&mut self) {
        let Some((mut secs, centis)) = self.gnss.fix.utc_seconds_since_2000() else {
            return;
        };
        if secs < RTC_VALID_MIN {
            return;
        }

        // The NMEA time is latched when the sentence is produced. Wait for the
        // next whole UTC second, then write CNT: the hardware reloads the
        // prescaler with PRL, so the sub-second phase starts at zero exactly on
        // that boundary. This gives 0.1 s display alignment without a PPS line.
        let wait_cs = 100 - centis as u32;
        bsp::Board::wdt_feed();
        hal::delay::delay_ms(wait_cs * 10);
        secs += 1;
        RealTimeClock::set_seconds(secs);
        self.stop_gps();
        self.refresh_clock(true);
    }

    fn send_line(&mut self, text: &str) {
        // While the GNSS owns USART1, never send diagnostics into the module.
        if !self.gps_sync {
            sayln!("{}", text);
        }
        self.reply(text.as_bytes());
        self.reply(b"\n");
    }

    /// `F`: dump the flash timing/protection state without touching any page.
    fn flash_diag(&mut self) {
        let mut line: String<96> = String::new();
        line.clear();
        let _ = write!(
            line,
            "OTP {:08X} {:08X} {:08X} {:08X} {:08X}",
            unsafe { (0x1FFF_3288 as *const u32).read_volatile() },
            unsafe { (0x1FFF_3290 as *const u32).read_volatile() },
            unsafe { (0x1FFF_3298 as *const u32).read_volatile() },
            unsafe { (0x1FFF_32A0 as *const u32).read_volatile() },
            unsafe { (0x1FFF_32A8 as *const u32).read_volatile() },
        );
        self.send_line(line.as_str());

        line.clear();
        let _ = write!(
            line,
            "TIM TS0={} TS1={} TS2P={} TPS3={} TS3={}",
            unsafe { pflash::FLASH_TS0.read_volatile() },
            unsafe { pflash::FLASH_TS1.read_volatile() },
            unsafe { pflash::FLASH_TS2P.read_volatile() },
            unsafe { pflash::FLASH_TPS3.read_volatile() },
            unsafe { pflash::FLASH_TS3.read_volatile() },
        );
        self.send_line(line.as_str());

        line.clear();
        let _ = write!(
            line,
            "TIM PERTPE={} SMERTPE={} PRGTPE={} PRETPE={}",
            unsafe { pflash::FLASH_PERTPE.read_volatile() },
            unsafe { pflash::FLASH_SMERTPE.read_volatile() },
            unsafe { pflash::FLASH_PRGTPE.read_volatile() },
            unsafe { pflash::FLASH_PRETPE.read_volatile() },
        );
        self.send_line(line.as_str());

        line.clear();
        let _ = write!(
            line,
            "WRP {:08X} SDKR {:08X} OPTR {:08X} ICSCR {:08X}",
            unsafe { pflash::FLASH_WRPR.read_volatile() },
            unsafe { (0x4002_2024 as *const u32).read_volatile() },
            unsafe { pflash::FLASH_OPTR.read_volatile() },
            unsafe { (0x4002_1004 as *const u32).read_volatile() },
        );
        self.send_line(line.as_str());
    }

    /// `E`: program, erase and verify one scratch page (`0x08010000`).
    fn flash_erase_test(&mut self) {
        const SCRATCH: u32 = 0x0801_0000;
        let mut page = [0u8; 256];
        for (i, slot) in page.iter_mut().enumerate() {
            *slot = (i as u8) ^ 0x5A;
        }
        self.send_line("ERASE TEST @08010000");
        if InternalFlash::program_page(SCRATCH, &page).is_err() {
            self.send_line("PROGRAM ERR");
            return;
        }
        if InternalFlash::erase_page(SCRATCH).is_err() {
            self.send_line("ERASE ERR");
            return;
        }
        let mut blank = true;
        unsafe {
            let ptr = SCRATCH as *const u32;
            for i in 0..64 {
                if ptr.add(i).read_volatile() != 0xFFFF_FFFF {
                    blank = false;
                    break;
                }
            }
        }
        self.send_line(if blank { "ERASE OK" } else { "ERASE FAIL" });
    }

    /// `G`: dump the current NMEA/UTC sync state without touching the UART.
    fn gnss_diag(&mut self) {
        let mut line: String<96> = String::new();
        let _ = write!(
            line,
            "GNSS seq={} utc={:06} date={:06} cs={} lat={}",
            self.gnss.time_seq,
            self.gnss.fix.utc_hhmmss,
            self.gnss.fix.date_ddmmyy,
            self.gnss.fix.utc_centis,
            self.gnss.fix.lat_e7,
        );
        self.send_line(line.as_str());
        line.clear();
        let _ = write!(
            line,
            "GNSS lon={} sats={} fixq={} valid={} sync={} rtc={}",
            self.gnss.fix.lon_e7,
            self.gnss.fix.sats,
            self.gnss.fix.fix_quality,
            self.gnss.fix.valid as u8,
            self.gps_sync as u8,
            RealTimeClock::get_seconds(),
        );
        self.send_line(line.as_str());
    }

    // ── FT8 receive ────────────────────────────────────────────────────────

    #[cfg(feature = "ft8")]
    fn start_ft8(&mut self) {
        say("FT8: tuning 144.460 MHz FM");
        let _ = hal::adc::Adc::init();
        let chip = self.hw.radio.chip_mut();
        chip.attach_calibration(crate::calibration_mut());
        chip.set_filter_path(144_460_000);
        chip.set_filter_bandwidth(FilterBw::Narrow);
        RfModulation::set_modulation(chip, ModulationMode::Fm);
        chip.set_frequency(Frequency::from(144_460_000u32));
        chip.set_af(AfType::Fm);
        chip.set_volume_level(5);
        RfSquelch::set_squelch_level(chip, 0);
        chip.set_agc(true);
        RfAudioPath::mute_audio(chip, false);

        audio_dma::start_rx_dma_24khz_k10(hal::rcc::sysclk_hz());
        let rx = ft8_rx();
        rx.init_in_place();
        rx.set_max_iters(10);
        self.ft8.started = true;
        self.ft8.slot = RealTimeClock::get_seconds() / 15;
        self.ft8.dirty = true;
        say("FT8: capture started");
    }

    #[cfg(feature = "ft8")]
    fn ft8_poll(&mut self) {
        let mut buf = [0i16; audio_dma::AUDIO_RX_HALF_SAMPLES];
        while let Some(half) = audio_dma::poll_rx_half() {
            for (i, &sample) in half.iter().enumerate() {
                buf[i] = (((sample & 0x0FFF) as i32 - 2048) << 4) as i16;
            }
            let mut peak = 0u16;
            for &value in buf.iter() {
                let mag = value.unsigned_abs();
                if mag > peak {
                    peak = mag;
                }
            }
            self.ft8.peak = peak;
            self.ft8.samples = self.ft8.samples.wrapping_add(audio_dma::AUDIO_RX_HALF_SAMPLES as u32);
            bsp::Board::wdt_feed();
            let rx = ft8_rx();
            rx.push_24k(&buf, |hit| self.on_hit(hit));
        }
    }

    #[cfg(feature = "ft8")]
    fn on_hit(&mut self, hit: StreamHit) {
        let mut hash = uft8::NoHash;
        let Ok(text) = uft8::decode_message(&hit.payload, &mut hash) else {
            return;
        };
        let raw = text.as_str();
        let end = raw.len().min(31);
        let mut line = Ft8Line {
            text: String::new(),
            snr: hit.snr_db,
            freq: hit.freq_hz_tenths() / 10,
        };
        let _ = line.text.push_str(&raw[..end]);
        if self.ft8.lines.is_full() {
            let _ = self.ft8.lines.remove(0);
        }
        let _ = self.ft8.lines.push(line);
        self.ft8.dirty = true;

        let mut s: String<64> = String::new();
        let _ = write!(
            s,
            "FT8 {} {}Hz {}\r\n",
            hit.snr_db,
            hit.freq_hz_tenths() / 10,
            raw
        );
        let _ = self.hw.usb.cdc_write(s.as_bytes());
    }

    #[cfg(feature = "ft8")]
    fn render_ft8_lines(&mut self) {
        let canvas = crate::system_canvas();
        canvas.fill_rect(0, 8, 128, 56, Color::Clear);
        let status = if self.gps_sync {
            "GPS SYNC"
        } else if !self.ft8.started {
            "WAIT TIME"
        } else {
            "FT8 144.460 FM"
        };
        draw_str(canvas, 0, 14, status, &FONT, Color::Fill);
        for (i, line) in self.ft8.lines.iter().enumerate() {
            let y = 22 + (i as i16) * 8;
            let mut s: String<40> = String::new();
            let _ = write!(s, "{:+} {} {}", line.snr, line.freq, line.text.as_str());
            draw_str_max_x(canvas, 0, y, s.as_str(), &FONT, Color::Fill, 128);
        }
        self.hw.lcd.blit(canvas);
    }



    #[cfg(feature = "ft8")]
    fn adc_sw_test(&mut self) {
        let t = 0x4001_4000u32;
        unsafe {
            ((t + 0x04) as *mut u32).write_volatile(0x0020);
            let cr2 = padc::ADC_CR2.read_volatile();
            padc::ADC_CR2.write_volatile(
                (cr2 & !padc::CR2_EXTSEL_MASK) | padc::CR2_EXTSEL_SWSTART | padc::CR2_DMA,
            );
            padc::ADC_CR2.write_volatile(padc::ADC_CR2.read_volatile() | padc::CR2_SWSTART);
        }
        for _ in 0..20_000 {
            core::hint::spin_loop();
        }
        let mut s: String<96> = String::new();
        let _ = write!(
            s,
            "Q CR2={:08X} TIMCR2={} NDTR={} ISR={:08X}",
            unsafe { padc::ADC_CR2.read_volatile() },
            unsafe { ((t + 0x04) as *const u32).read_volatile() },
            unsafe { pdma::cndtr(1).read_volatile() },
            unsafe { pdma::DMA_ISR.read_volatile() }
        );
        self.send_line(s.as_str());
    }

    #[cfg(feature = "ft8")]
    fn adc_diag(&mut self) {
        let mut s: String<96> = String::new();
        let _ = write!(
            s,
            "ADC CR2={:08X} SR={:08X} SQR1={:08X} SQR3={:08X} DR={:04X}",
            unsafe { padc::ADC_CR2.read_volatile() },
            unsafe { padc::ADC_SR.read_volatile() },
            unsafe { padc::ADC_SQR1.read_volatile() },
            unsafe { padc::ADC_SQR3.read_volatile() },
            unsafe { padc::ADC_DR.read_volatile() } & 0x0FFF
        );
        self.send_line(s.as_str());
        s.clear();
        let t = 0x4001_4000u32;
        let rd = |off: u32| unsafe { ((t + off) as *const u32).read_volatile() };
        let _ = write!(
            s,
            "TIM15 CR1={} CR2={} PSC={} ARR={} CNT={}",
            rd(0x00),
            rd(0x04),
            rd(0x28),
            rd(0x2C),
            rd(0x24)
        );
        self.send_line(s.as_str());
        s.clear();
        let _ = write!(
            s,
            "DMA ISR={:08X} CCR={:08X} NDTR={} PAR={:08X} MAR={:08X}",
            unsafe { pdma::DMA_ISR.read_volatile() },
            unsafe { pdma::ccr(1).read_volatile() },
            unsafe { pdma::cndtr(1).read_volatile() },
            unsafe { pdma::cpar(1).read_volatile() },
            unsafe { pdma::cmar(1).read_volatile() }
        );
        self.send_line(s.as_str());
        s.clear();
        let cmar = unsafe { pdma::cmar(1).read_volatile() } as *const u16;
        let b0 = unsafe { cmar.read_volatile() };
        let bl = unsafe { cmar.add(audio_dma::AUDIO_RX_BUF_SAMPLES - 1).read_volatile() };
        let moder = unsafe { (0x5000_0400u32 as *const u32).read_volatile() };
        let _ = write!(
            s,
            "GPIOB MODER={:08X} CFGR3={:08X} buf0={} buf_last={} samples={}",
            moder,
            unsafe { (0x4001_0008u32 as *const u32).read_volatile() },
            b0,
            bl,
            self.ft8.samples
        );
        self.send_line(s.as_str());
    }

    #[cfg(feature = "ft8")]
    fn run_ft8(&mut self) -> ! {
        let mut last_slot_ms = 0u32;
        let mut last_render = 0u32;
        loop {
            bsp::Board::wdt_feed();
            #[cfg(feature = "usb")]
            self.poll_usb();
            if self.gps_sync {
                self.gps_poll();
            } else {
                while let Some(b) = bsp::Board::uart_try_read_byte() {
                    self.handle_uart(b);
                }
            }

            let now = hal::delay::millis();
            if now.wrapping_sub(self.last_clock_ms) >= 100 {
                self.last_clock_ms = now;
                self.refresh_clock(false);
            }

            if now.wrapping_sub(last_slot_ms) >= 10 {
                last_slot_ms = now;
                if !self.gps_sync {
                    let secs = RealTimeClock::get_seconds();
                    if secs >= RTC_VALID_MIN {
                        if !self.ft8.started {
                            self.start_ft8();
                        } else {
                            let slot = secs / 15;
                            if slot != self.ft8.slot {
                                self.ft8.slot = slot;
                                ft8_rx().reset_in_place();
                            }
                        }
                    }
                }
            }

            if self.ft8.started {
                self.ft8_poll();
                if self.ft8.dirty || now.wrapping_sub(last_render) >= 1_000 {
                    self.ft8.dirty = false;
                    last_render = now;
                    self.render_ft8_lines();
                }
            }

            hal::delay::delay_ms(1);
        }
    }

    #[cfg(feature = "usb")]
    fn poll_usb(&mut self) {
        let _ = self.hw.usb.poll();
        let mut buf = [0u8; 128];
        let n = self.hw.usb.cdc_read(&mut buf);
        for &b in &buf[..n] {
            self.handle_usb_byte(b);
        }
    }

    fn reply(&mut self, msg: &[u8]) {
        #[cfg(feature = "usb")]
        {
            let _ = self.hw.usb.cdc_write(msg);
        }
        #[cfg(not(feature = "usb"))]
        {
            let _ = msg;
        }
    }

    fn handle_usb_byte(&mut self, b: u8) {
        if self.upload.active {
            self.upload_byte(b);
            return;
        }
        if b == b'\r' || b == b'\n' {
            if self.usb_line.as_str().eq_ignore_ascii_case("DFU")
                || self.usb_line.as_str().eq_ignore_ascii_case("FLASH")
            {
                self.enter_bootloader();
            } else if self.usb_line.as_str().eq_ignore_ascii_case("COMMIT") {
                self.commit_upload();
            } else if self.usb_line.len() > 6
                && self.usb_line.as_str()[..6].eq_ignore_ascii_case("UPLOAD")
            {
                self.begin_upload();
            } else if self.usb_line.len() == 1 {
                let cmd = self.usb_line.as_bytes()[0];
                self.handle_uart(cmd);
            }
            self.usb_line.clear();
        } else if (0x20..=0x7e).contains(&b) {
            if self.usb_line.len() < self.usb_line.capacity() {
                let _ = self.usb_line.push(b as char);
            }
        }
    }

    fn begin_upload(&mut self) {
        let parsed = parse_upload_header(self.usb_line.as_str());
        let (len, expected) = match parsed {
            Some(v) => v,
            None => {
                self.reply(b"ERR header\n");
                return;
            }
        };
        let span = match len.checked_add(UPLOAD_PAGE as u32 - 1) {
            Some(v) => v & !(UPLOAD_PAGE as u32 - 1),
            None => 0,
        };
        if len == 0 || span > MAX_STAGE_SPAN {
            self.reply(b"ERR size\n");
            return;
        }
        self.upload = UploadState::new();
        self.upload.active = true;
        self.upload.len = len;
        self.upload.span = span;
        self.upload.stage = FLASH_TOP - span;
        self.upload.expected = expected;
        self.reply(b"READY\n");
    }

    fn upload_byte(&mut self, b: u8) {
        self.upload.crc = CrcEngine::crc32_update(self.upload.crc, core::slice::from_ref(&b));
        self.upload.page[self.upload.fill] = b;
        self.upload.fill += 1;
        self.upload.written += 1;

        if self.upload.fill == UPLOAD_PAGE {
            let addr = self.upload.stage + self.upload.written - UPLOAD_PAGE as u32;
            let page = self.upload.page;
            if InternalFlash::program_page(addr, &page).is_err() {
                self.upload.active = false;
                self.upload.fill = 0;
                self.reply(b"ERR flash\n");
                return;
            }
            self.upload.fill = 0;
        }

        if self.upload.written == self.upload.len {
            self.finish_upload();
        }
    }

    fn finish_upload(&mut self) {
        if self.upload.fill > 0 {
            for slot in &mut self.upload.page[self.upload.fill..] {
                *slot = 0xFF;
            }
            let addr = self.upload.stage + (self.upload.written & !(UPLOAD_PAGE as u32 - 1));
            let page = self.upload.page;
            if InternalFlash::program_page(addr, &page).is_err() {
                self.upload.active = false;
                self.upload.fill = 0;
                self.reply(b"ERR flash\n");
                return;
            }
            self.upload.fill = 0;
        }

        self.upload.active = false;
        if !self.upload.crc != self.upload.expected {
            self.upload.verified = false;
            self.reply(b"BADCRC\n");
            return;
        }

        let sp = unsafe { (self.upload.stage as *const u32).read_volatile() };
        let reset = unsafe { ((self.upload.stage + 4) as *const u32).read_volatile() };
        let sp_ok = (sp & 0xFFF0_0000) == 0x2000_0000 && sp <= 0x2000_4000;
        let reset_ok = (APP_BASE..FLASH_TOP).contains(&reset);
        if !sp_ok || !reset_ok {
            self.upload.verified = false;
            self.reply(b"BADIMG\n");
            return;
        }

        self.upload.verified = true;
        self.reply(b"OK\n");
    }

    fn commit_upload(&mut self) {
        if !self.upload.verified {
            self.reply(b"NOIMG\n");
            return;
        }
        self.reply(b"GO\n");
        hal::delay::delay_ms(100);
        bsp::Board::wdt_feed();
        self.upload.active = false;
        unsafe {
            InternalFlash::copy_and_reset(self.upload.stage, APP_BASE, self.upload.span);
        }
    }

    /// Write the Quansheng backup-domain RTC_ALR handoff tag and reset into the
    /// stock bootloader. No PTT and no side K-plug needed.
    fn enter_bootloader(&mut self) -> ! {
        #[cfg(feature = "usb")]
        {
            let _ = self.hw.usb.cdc_write(b"OK DFU\r\n");
        }
        hal::delay::delay_ms(100);
        bsp::Board::wdt_feed();
        unsafe {
            write_dfu_rtc_alarm();
        }
        cortex_m::asm::dsb();
        unsafe {
            core::ptr::write_volatile(0xE000_ED0C as *mut u32, 0x05FA_0004);
        }
        loop {
            cortex_m::asm::wfi();
        }
    }

    // ── Individual tests ────────────────────────────────────────────────────

    fn cmd_radio(&mut self) -> Outcome {
        let chip = self.hw.radio.chip_mut();
        let id = chip.read_chip_id();
        if id == 0x4819 || id == 0x4829 {
            let dbm = chip.get_rssi_dbm();
            outcome!(true, "id {:04X} {}dBm", id, dbm)
        } else {
            outcome!(false, "id {:04X}", id)
        }
    }

    fn cmd_fm(&mut self) -> Outcome {
        match self.fm.init() {
            Ok(()) => {
                let chip = self.fm.read_reg(drivers::bk1080::REG_CHIP_ID).unwrap_or(0);
                let _ = self.fm.set_frequency_10khz(10_000); // 100.00 MHz
                let out = outcome!(
                    true,
                    "id {:04X} rssi {} snr {}",
                    chip,
                    self.fm.get_rssi(),
                    self.fm.get_snr()
                );
                let _ = self.fm.power_down();
                out
            }
            Err(_) => outcome!(false, "no ACK 0x40"),
        }
    }

    fn cmd_si4732(&mut self) -> Outcome {
        match self.si.power_up_am() {
            Ok(()) => {
                let _ = self.si.tune_khz(7_100, Si4732Mode::Am);
                let out = match self.si.get_rsq() {
                    Ok(rsq) => outcome!(
                        true,
                        "AM rssi {} snr {}",
                        rsq.rssi_dbuv,
                        rsq.snr_db
                    ),
                    Err(_) => outcome!(false, "no RSQ"),
                };
                let _ = self.si.power_down();
                out
            }
            Err(_) => outcome!(false, "no ACK 0x11"),
        }
    }

    fn cmd_gnss(&mut self) -> Outcome {
        if self.gps_sync {
            return outcome!(false, "sync active");
        }
        // BK4829 GPIO6 = GNSS LDO enable + BL1551B mux select.
        self.hw.radio.chip_mut().set_gpio_pin(6, true);
        bsp::Board::uart_set_baud(GNSS_BAUD);
        hal::delay::delay_ms(300);

        let start = hal::delay::millis();
        let mut bytes = 0u32;
        let mut fixes = 0u32;
        while hal::delay::millis().wrapping_sub(start) < 2_000 {
            bsp::Board::wdt_feed();
            while let Some(b) = bsp::Board::uart_try_read_byte() {
                bytes += 1;
                if self.gnss.push_byte(b) {
                    fixes += 1;
                }
            }
            hal::delay::delay_ms(2);
        }

        bsp::Board::uart_set_baud(CONSOLE_BAUD);
        self.hw.radio.chip_mut().set_gpio_pin(6, false);

        outcome!(
            bytes > 0,
            "{}B {}fix {}sat",
            bytes,
            fixes,
            self.gnss.fix.sats
        )
    }

    fn cmd_flash(&mut self) -> Outcome {
        let mut flash = Py25q16FlashDriver::new(bsp::FlashBus);
        flash.init();
        let id = flash.read_jedec_id();
        flash.deep_power_down();
        outcome!(id != 0 && id != 0xFFFFFF, "jedec {:06X}", id)
    }

    fn cmd_keys(&mut self) -> Outcome {
        let mask = self.hw.key_scanner.poll_raw_mask();
        outcome!(true, "raw {:08X}", mask)
    }

    fn cmd_battery(&mut self) -> Outcome {
        let (vbat, vref, temp) = self.adc.sample_injected_telemetry();
        let vdda_mv = if vref > 0 {
            (1_200u32 * 4_095 / vref as u32) as u16
        } else {
            3_300
        };
        let sign = if temp < 0 { '-' } else { '+' };
        let t = temp.unsigned_abs();
        outcome!(true, "{} {}mV {}{}C", vbat, vdda_mv, sign, t / 10)
    }

    fn cmd_audio(&mut self) -> Outcome {
        let chip = self.hw.radio.chip_mut();
        let pwr = chip.capture_rx_pwr();
        let ok = chip.begin_tone_sequence();
        if ok {
            chip.step_tone_note(1_000);
            hal::delay::delay_ms(200);
            chip.mute_tone_note();
        }
        chip.finish_tone_teardown(pwr);
        outcome!(ok, "1kHz 200ms")
    }

    fn cmd_usb(&mut self) -> Outcome {
        #[cfg(feature = "usb")]
        {
            outcome!(
                true,
                "conn {} cfg {}",
                self.hw.usb.is_connected() as u8,
                self.hw.usb.is_configured() as u8
            )
        }
        #[cfg(not(feature = "usb"))]
        {
            outcome!(false, "not built")
        }
    }

    fn cmd_lcd(&mut self) -> Outcome {
        self.lcd_pattern();
        hal::delay::delay_ms(300);
        outcome!(true, "spi ok")
    }

    fn lcd_pattern(&mut self) {
        let canvas = crate::system_canvas();
        canvas.clear();
        for page in 0..8usize {
            for col in 0..128usize {
                let byte = if (page ^ col) & 1 == 0 { 0xAA } else { 0x55 };
                canvas.write_page_byte(page, col, byte);
            }
        }
        canvas.mark_all_dirty();
        self.hw.lcd.blit(canvas);
    }

    // ── Dispatch ────────────────────────────────────────────────────────────

    fn run_test(&mut self, idx: usize) {
        bsp::Board::wdt_feed();
        let outcome = match idx {
            0 => self.cmd_radio(),
            1 => self.cmd_fm(),
            2 => self.cmd_si4732(),
            3 => self.cmd_gnss(),
            4 => self.cmd_flash(),
            5 => self.cmd_lcd(),
            6 => self.cmd_keys(),
            7 => self.cmd_battery(),
            8 => self.cmd_audio(),
            9 => self.cmd_usb(),
            _ => outcome!(false, "?"),
        };
        sayln!("{}: {}", ITEM_NAMES[idx], outcome.text.as_str());
        self.ui.set(idx, outcome);
        self.redraw();
    }

    fn handle_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Up => {
                self.ui.move_by(-1);
                self.redraw();
            }
            KeyCode::Down => {
                self.ui.move_by(1);
                self.redraw();
            }
            KeyCode::Menu => {
                let idx = self.ui.selected;
                self.run_test(idx);
            }
            KeyCode::Exit => {
                for idx in 0..ITEMS {
                    self.run_test(idx);
                }
            }
            _ => {}
        }
    }

    fn handle_uart(&mut self, b: u8) {
        match b {
            b'r' => self.run_test(0),
            b'f' => self.run_test(1),
            b's' => self.run_test(2),
            b'g' => self.run_test(3),
            b'm' => self.run_test(4),
            b'l' => self.run_test(5),
            b'k' => self.run_test(6),
            b'b' => self.run_test(7),
            b'a' => self.run_test(8),
            b'u' => self.run_test(9),
            b't' => {
                let text = self.clock_text();
                if !self.gps_sync {
                    sayln!("{}", text.as_str());
                }
                let mut line: String<40> = String::new();
                let _ = write!(line, "{}\n", text.as_str());
                self.reply(line.as_bytes());
            }
            b'G' => self.gnss_diag(),
            b'y' | b'Y' => {
                sayln!("GNSS re-sync requested");
                self.start_gps_sync();
            }
            b'F' => self.flash_diag(),
            b'E' => self.flash_erase_test(),
            #[cfg(feature = "ft8")]
            b'P' => {
                let mut s: String<80> = String::new();
                let _ = write!(
                    s,
                    "FT8 peak={} samples={} slot={} started={} lines={}",
                    self.ft8.peak,
                    self.ft8.samples,
                    self.ft8.slot,
                    self.ft8.started as u8,
                    self.ft8.lines.len()
                );
                self.send_line(s.as_str());
            }
            #[cfg(feature = "ft8")]
            b'D' => self.adc_diag(),
            #[cfg(feature = "ft8")]
            b'Q' => self.adc_sw_test(),
            b'd' | b'D' => self.enter_bootloader(),
            _ => {}
        }
    }
}

/// Quansheng stock-bootloader handoff: program the backup-domain RTC alarm
/// `0xA5004900` and reset.
///
/// K1/K5v3 bootloaders treat this tag as a DFU request. The K10 Pro 8.01.10
/// bootloader ignores it and simply re-enters the application (verified on
/// hardware), so on K10 this command only reboots. USB-only updates therefore
/// use the `UPLOAD`/`COMMIT` path instead of a bootloader handoff.
unsafe fn write_dfu_rtc_alarm() {
    unsafe {
        const RCC_APB1ENR: u32 = 0x4002_103C;
        const PWR_CR1: u32 = 0x4000_7000;

        let apb1 = RCC_APB1ENR as *mut u32;
        let v = core::ptr::read_volatile(apb1);
        core::ptr::write_volatile(apb1, v | (1 << 28) | (1 << 10)); // PWR | RTCAPB

        let pwr = PWR_CR1 as *mut u32;
        let v = core::ptr::read_volatile(pwr);
        core::ptr::write_volatile(pwr, v | (1 << 8)); // DBP

        let csr = (RCC_APB1ENR + 0x24) as *mut u32;
        let v = core::ptr::read_volatile(csr);
        core::ptr::write_volatile(csr, v | 1); // LSION
        for _ in 0..200_000 {
            if (core::ptr::read_volatile(csr) & 2) != 0 {
                break;
            }
        }

        let bdcr = (RCC_APB1ENR + 0x20) as *mut u32;
        let v = core::ptr::read_volatile(bdcr);
        core::ptr::write_volatile(bdcr, v | 0x8200); // RTCSEL=LSI | RTCEN

        let crl = 0x4000_2804 as *mut u32;
        for _ in 0..200_000 {
            if (core::ptr::read_volatile(crl) & (1 << 5)) != 0 {
                break;
            }
        }
        let v = core::ptr::read_volatile(crl);
        core::ptr::write_volatile(crl, v | (1 << 4)); // CNF
        core::ptr::write_volatile(0x4000_2820 as *mut u32, 0xA500); // ALRH
        core::ptr::write_volatile(0x4000_2824 as *mut u32, 0x4900); // ALRL
        let v = core::ptr::read_volatile(crl);
        core::ptr::write_volatile(crl, v & !(1 << 4));
        for _ in 0..200_000 {
            if (core::ptr::read_volatile(crl) & (1 << 5)) != 0 {
                break;
            }
        }
    }
}

pub fn run(hw: &'static mut SystemHardware<'static>, _boot_start_ms: u32) -> ! {
    bsp::Board::uart_set_baud(CONSOLE_BAUD);
    py32_hal::wdt::Watchdog::start(6_000);

    let mut harness = Harness::new(hw);
    harness.boot();

    #[cfg(feature = "ft8")]
    harness.run_ft8();

    #[cfg(not(feature = "ft8"))]
    {
        say("=== KERN K10 Pro bring-up (screen UI) ===");

        loop {
            bsp::Board::wdt_feed();

            harness.hw.key_scanner.scan_with_dt(10);
            if let Some((key, state)) = harness.hw.key_scanner.pop_event() {
                if state == KeyState::Pressed {
                    harness.handle_key(key);
                }
            }

            #[cfg(feature = "usb")]
            harness.poll_usb();

            if harness.gps_sync {
                harness.gps_poll();
            } else {
                while let Some(b) = bsp::Board::uart_try_read_byte() {
                    harness.handle_uart(b);
                }
            }

            let now = hal::delay::millis();
            if now.wrapping_sub(harness.last_clock_ms) >= 100 {
                harness.last_clock_ms = now;
                harness.refresh_clock(false);
            }

            // Keep UART/USB responsive while syncing time or streaming an image.
            let idle_ms = if harness.gps_sync || harness.upload.active {
                1
            } else {
                10
            };
            hal::delay::delay_ms(idle_ms);
        }
    }
}
