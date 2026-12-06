//! Audio hardware abstraction traits.

/// Low-level Audio Power Amplifier (PA) Hardware Control.
pub trait AudioPa {
    fn enable(&mut self);
    fn disable(&mut self);
    fn is_enabled(&self) -> bool;
}

/// Continuous Audio Input & ADC Sampling Hardware Control.
pub trait AudioCapture {
    fn start_capture(&mut self, rate_hz: u16) -> Result<(), ()>;
    fn read_samples(&mut self, out: &mut [i16]) -> usize;
    fn stop_capture(&mut self);
    fn is_capturing(&self) -> bool;
}

/// Low-level MCU ADC/DAC analog voice frontend backing `AudioCaptureDriver`.
pub trait VoiceAdcBackend {
    /// Power up DC bias DAC + ADC and select the microphone input channel.
    fn begin_voice_bias(&mut self);
    /// Re-select the voice ADC channel (guards against battery telemetry sharing the ADC).
    fn select_voice_channel(&mut self);
    /// Perform one 12-bit ADC conversion on the active voice channel.
    fn read_voice_sample(&mut self) -> i32;
    /// Power down DC bias DAC and restore default ADC channel.
    fn end_voice_bias(&mut self);
    /// Non-blocking abort probe (e.g. keypad press during capture batch).
    fn should_abort(&self) -> bool;
}

/// Baseband / audio sample encoding (Audit §2 & Blueprint Rev 2 §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SampleEncoding {
    Pcm16Mono = 0,
    Iq16 = 1,
}

/// Stream format descriptor for DMA-backed audio or IQ capture/playback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct SampleFormat {
    pub rate_hz: u32,
    pub block_samples: u16,
    pub encoding: SampleEncoding,
    pub _reserved: u8,
}

/// Timestamped DMA ring-buffer stream event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleEvent {
    HalfReady { timestamp_us: u32 },
    FullReady { timestamp_us: u32 },
    Overrun { dropped_blocks: u16 },
}

/// Typed audio/baseband streaming error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SampleError {
    Busy = 1,
    UnsupportedRate = 2,
    DmaFault = 3,
}

/// Timestamped, DMA-friendly baseband/audio stream contract.
pub trait SampleStream {
    fn format(&self) -> SampleFormat;
    fn start(&mut self) -> Result<(), SampleError>;
    fn poll_event(&mut self) -> Result<Option<SampleEvent>, SampleError>;
    fn stop(&mut self);
}
