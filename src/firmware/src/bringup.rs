//! K10 Pro bring-up harness (`--features bringup`).
//!
//! Every peripheral driver is constructed and initialized here. The LCD is the
//! primary status display: a list of tests with `--` / `OK` / `!!` and a short
//! result. Keys: UP/DOWN select, MENU/OK run, EXIT run all. USART1 commands are
//! still accepted as a fallback, but nothing depends on a serial console.
//!
//! USART1 letters: h help, r BK4829, f BK1080, s Si4732, g GNSS, m flash,
//! l LCD, k keypad, b battery, a audio, u USB, i info.

use core::fmt::Write as _;

use crypto::crc::CrcEngine;
use heapless::String;
use py32_hal as hal;
use py32_hal::flash::InternalFlash;
use py32_hal::gpio::Pin;

use crate::hardware::SystemHardware;
use drivers::bk1080::Bk1080;
use drivers::gnss::NmeaParser;
use drivers::py25q16::Py25q16FlashDriver;
use drivers::si4732::{Si4732, Si4732Bus, Si4732Mode};
use drivers::st7565::St7565;
use gfx::assets::fonts::tomthumb::FONT;
use gfx::text::draw_str;
use gfx::Color;
use kernel::event::{KeyCode, KeyState};

const CONSOLE_BAUD: u32 = 115_200;
const GNSS_BAUD: u32 = 9_600;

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
}

impl Ui {
    fn new() -> Self {
        Self {
            selected: 0,
            top: 0,
            rows: core::array::from_fn(|_| Row::new()),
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

        draw_str(canvas, 0, 6, "K10 BRINGUP", &FONT, Color::Fill);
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
        }
    }

    fn boot(&mut self) {
        self.hw.lcd.init();
        self.hw.backlight.init();
        self.hw.backlight.set_mode(drivers::backlight::BacklightMode::On);
        self.hw.backlight.wake();
        self.hw.key_scanner.configure(500);
        self.hw.audio.init();
        self.hw.audio.enable();
        self.hw.audio.set_volume(5);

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

        self.redraw();
    }

    fn redraw(&mut self) {
        let (ui, hw) = (&mut self.ui, &mut self.hw);
        ui.render(&mut hw.lcd);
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

        while let Some(b) = bsp::Board::uart_try_read_byte() {
            harness.handle_uart(b);
        }

        // Keep the USB receive path responsive while an image is streaming in.
        hal::delay::delay_ms(if harness.upload.active { 0 } else { 10 });
    }
}
