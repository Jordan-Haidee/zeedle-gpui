use std::{
    f32::consts::PI,
    num::NonZero,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use rodio::Source;
use rustfft::{Fft, FftPlanner, num_complex::Complex};

pub(crate) const FFT_SIZE: usize = 256;
pub(crate) const SPECTRUM_BINS_PER_CH: usize = 24;
pub(crate) const SPECTRUM_BINS: usize = SPECTRUM_BINS_PER_CH * 2;

pub(crate) fn default_spectrum() -> Vec<f32> {
    vec![0.0; SPECTRUM_BINS]
}

pub(crate) struct SpectrumChunk {
    pub(crate) left: Vec<f32>,
    pub(crate) right: Vec<f32>,
}

pub(crate) struct TapSource<S> {
    inner: S,
    ch_count: u16,
    frame_index: u16,
    left_buf: Vec<f32>,
    right_buf: Vec<f32>,
    tx: mpsc::SyncSender<SpectrumChunk>,
    spectrum_enabled: Arc<AtomicBool>,
}

impl<S> TapSource<S> {
    pub(crate) fn new(
        inner: S,
        tx: mpsc::SyncSender<SpectrumChunk>,
        spectrum_enabled: Arc<AtomicBool>,
    ) -> Self
    where
        S: Source<Item = f32>,
    {
        let ch_count = inner.channels().get();
        Self {
            inner,
            ch_count,
            frame_index: 0,
            left_buf: Vec::with_capacity(FFT_SIZE),
            right_buf: Vec::with_capacity(FFT_SIZE),
            tx,
            spectrum_enabled,
        }
    }
}

impl<S> Iterator for TapSource<S>
where
    S: Source<Item = f32>,
{
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        let sample = self.inner.next()?;
        let channel = self.frame_index;
        self.frame_index += 1;

        if self.frame_index >= self.ch_count {
            self.frame_index = 0;
        }

        if !self.spectrum_enabled.load(Ordering::Relaxed) {
            return Some(sample);
        }

        if self.ch_count <= 1 {
            self.left_buf.push(sample);
            self.right_buf.push(sample);
        } else if channel == 0 {
            self.left_buf.push(sample);
        } else if channel == 1 {
            self.right_buf.push(sample);
        }

        if self.left_buf.len() >= FFT_SIZE && self.right_buf.len() >= FFT_SIZE {
            let mut left = Vec::with_capacity(FFT_SIZE);
            let mut right = Vec::with_capacity(FFT_SIZE);
            std::mem::swap(&mut left, &mut self.left_buf);
            std::mem::swap(&mut right, &mut self.right_buf);
            let _ = self.tx.try_send(SpectrumChunk { left, right });
        }

        Some(sample)
    }
}

impl<S> Source for TapSource<S>
where
    S: Source<Item = f32>,
{
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }

    fn channels(&self) -> NonZero<u16> {
        self.inner.channels()
    }

    fn sample_rate(&self) -> NonZero<u32> {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.frame_index = 0;
        self.left_buf.clear();
        self.right_buf.clear();
        self.inner.try_seek(pos)
    }
}

/// Turns consecutive stereo chunks into the 48 normalized bars shown by the
/// player. Shared by live playback and by offline capture so both see exactly
/// the same analysis for the same audio.
pub(crate) struct SpectrumAnalyzer {
    fft: Arc<dyn Fft<f32>>,
    buffer: Vec<Complex<f32>>,
    window: Vec<f32>,
    mags_left: Vec<f32>,
    mags_right: Vec<f32>,
    peak: f32,
}

impl SpectrumAnalyzer {
    pub(crate) fn new() -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let mut window = vec![0.0; FFT_SIZE];
        for (i, val) in window.iter_mut().enumerate() {
            *val = 0.5 - 0.5 * (2.0 * PI * i as f32 / (FFT_SIZE as f32)).cos();
        }
        Self {
            fft,
            buffer: vec![Complex { re: 0.0, im: 0.0 }; FFT_SIZE],
            window,
            mags_left: vec![0.0; FFT_SIZE / 2],
            mags_right: vec![0.0; FFT_SIZE / 2],
            peak: 1e-6,
        }
    }

    fn bars(mags: &[f32], peak: f32) -> Vec<f32> {
        let bin_size = (mags.len() / SPECTRUM_BINS_PER_CH).max(1);
        (0..SPECTRUM_BINS_PER_CH)
            .map(|b| {
                let start = b * bin_size;
                let end = if b == SPECTRUM_BINS_PER_CH - 1 {
                    mags.len()
                } else {
                    (b + 1) * bin_size
                };
                let mut sum = 0.0;
                for mag in mags.iter().take(end).skip(start) {
                    sum += mag;
                }
                let avg = sum / (end - start) as f32;
                (avg / peak).sqrt().clamp(0.0, 1.0)
            })
            .collect()
    }

    pub(crate) fn analyze(&mut self, left: &[f32], right: &[f32]) -> Vec<f32> {
        if left.len() != FFT_SIZE || right.len() != FFT_SIZE {
            return default_spectrum();
        }

        for i in 0..FFT_SIZE {
            self.buffer[i].re = left[i] * self.window[i];
            self.buffer[i].im = 0.0;
        }
        self.fft.process(&mut self.buffer);
        for (i, c) in self.buffer.iter().take(FFT_SIZE / 2).enumerate() {
            self.mags_left[i] = (c.re * c.re + c.im * c.im).sqrt();
        }

        for i in 0..FFT_SIZE {
            self.buffer[i].re = right[i] * self.window[i];
            self.buffer[i].im = 0.0;
        }
        self.fft.process(&mut self.buffer);
        for (i, c) in self.buffer.iter().take(FFT_SIZE / 2).enumerate() {
            self.mags_right[i] = (c.re * c.re + c.im * c.im).sqrt();
        }

        let mut max_mag = 0.0;
        for m in self.mags_left.iter().chain(self.mags_right.iter()) {
            if *m > max_mag {
                max_mag = *m;
            }
        }
        if max_mag > self.peak {
            self.peak = max_mag;
        }
        if self.peak < 1e-6 {
            self.peak = 1e-6;
        }

        let bars_left = Self::bars(&self.mags_left, self.peak);
        let bars_right = Self::bars(&self.mags_right, self.peak);
        self.peak *= 0.98;

        let mut bars = Vec::with_capacity(SPECTRUM_BINS);
        bars.extend(bars_left.into_iter().rev());
        bars.extend(bars_right);
        bars
    }
}

pub(crate) fn try_start_spectrum_worker(
    rx: mpsc::Receiver<SpectrumChunk>,
    spectrum: Arc<Mutex<Vec<f32>>>,
    spectrum_enabled: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let mut analyzer = SpectrumAnalyzer::new();

        while let Ok(chunk) = rx.recv() {
            if !spectrum_enabled.load(Ordering::Relaxed) {
                continue;
            }

            if chunk.left.len() != FFT_SIZE || chunk.right.len() != FFT_SIZE {
                continue;
            }

            let bars = analyzer.analyze(&chunk.left, &chunk.right);
            if let Ok(mut guard) = spectrum.lock() {
                *guard = bars;
            }
        }
    });
}
