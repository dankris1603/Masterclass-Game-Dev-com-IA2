#![allow(dead_code)]

use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioCue {
    Footstep,
    Jump,
    Attack,
    Hit,
    EnemyAlert,
    EnemyAttack,
    PlayerHit,
    EnemyDeath,
    PlayerDeath,
    ItemPickup,
    LevelUp,
    QuestAccept,
    QuestComplete,
    InventoryToggle,
    MinimapToggle,
    UiClick,
}

#[derive(Clone, Copy)]
enum WaveKind {
    Sine,
    Triangle,
    Saw,
    Noise,
    ThumpNoise,
}

struct ActiveVoice {
    wave: WaveKind,
    freq_start: f32,
    freq_end: f32,
    duration: f32,
    elapsed: f32,
    delay: f32,
    gain: f32,
    phase: f32,
}

impl ActiveVoice {
    fn new(
        wave: WaveKind,
        freq_start: f32,
        freq_end: f32,
        duration: f32,
        delay: f32,
        gain: f32,
    ) -> Self {
        Self {
            wave,
            freq_start,
            freq_end,
            duration: duration.max(0.005),
            elapsed: 0.0,
            delay,
            gain,
            phase: 0.0,
        }
    }
}

struct MixerState {
    voices: Vec<ActiveVoice>,
    rng_state: u32,
    wind_lpf: f32,
    wind_lfo_phase: f32,
}

impl MixerState {
    fn next_noise(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn push_voice(&mut self, voice: ActiveVoice) {
        if self.voices.len() >= 32 {
            self.voices.remove(0);
        }
        self.voices.push(voice);
    }
}

pub struct AudioSystem {
    pub output_device_name: Option<String>,
    mixer: Arc<Mutex<MixerState>>,
    master_volume_bits: Arc<AtomicU32>,
    wind_level_bits: Arc<AtomicU32>,
    _stream: Option<cpal::Stream>,
}

impl AudioSystem {
    pub fn new(master_volume: f32) -> Self {
        let mixer = Arc::new(Mutex::new(MixerState {
            voices: Vec::with_capacity(32),
            rng_state: 0x9E37_79B9,
            wind_lpf: 0.0,
            wind_lfo_phase: 0.0,
        }));
        let master_volume_bits = Arc::new(AtomicU32::new(master_volume.clamp(0.0, 1.0).to_bits()));
        let wind_level_bits = Arc::new(AtomicU32::new(0.0_f32.to_bits()));

        let host = cpal::default_host();
        let device = host.default_output_device();
        let output_device_name = device.as_ref().and_then(|dev| dev.name().ok());

        if let Some(ref name) = output_device_name {
            log::info!("Audio output device: {}", name);
        } else {
            log::warn!("No default audio output device detected.");
        }

        let stream = device.and_then(|dev| {
            let supported_config = dev.default_output_config().ok()?;
            let sample_format = supported_config.sample_format();
            let config: cpal::StreamConfig = supported_config.into();
            let sample_rate = config.sample_rate.0 as f32;
            let channels = config.channels as usize;

            let mixer_c = Arc::clone(&mixer);
            let vol_c = Arc::clone(&master_volume_bits);
            let wind_c = Arc::clone(&wind_level_bits);

            let err_fn = |err| log::error!("Audio stream error: {}", err);

            let built = match sample_format {
                cpal::SampleFormat::F32 => dev.build_output_stream(
                    &config,
                    move |data: &mut [f32], _| {
                        Self::render_buffer_f32(data, channels, sample_rate, &mixer_c, &vol_c, &wind_c);
                    },
                    err_fn,
                    None,
                ),
                cpal::SampleFormat::I16 => dev.build_output_stream(
                    &config,
                    move |data: &mut [i16], _| {
                        Self::render_buffer_i16(data, channels, sample_rate, &mixer_c, &vol_c, &wind_c);
                    },
                    err_fn,
                    None,
                ),
                cpal::SampleFormat::U16 => dev.build_output_stream(
                    &config,
                    move |data: &mut [u16], _| {
                        Self::render_buffer_u16(data, channels, sample_rate, &mixer_c, &vol_c, &wind_c);
                    },
                    err_fn,
                    None,
                ),
                _ => return None,
            };

            match built {
                Ok(s) => {
                    if let Err(e) = s.play() {
                        log::warn!("Failed to start audio stream: {}", e);
                        None
                    } else {
                        Some(s)
                    }
                }
                Err(e) => {
                    log::warn!("Failed to build audio stream: {}", e);
                    None
                }
            }
        });

        Self {
            output_device_name,
            mixer,
            master_volume_bits,
            wind_level_bits,
            _stream: stream,
        }
    }

    fn next_sample(
        state: &mut MixerState,
        dt: f32,
        master_vol: f32,
        wind_level: f32,
    ) -> f32 {
        let mut mix = 0.0_f32;
        let noise = state.next_noise();

        // Brisa ambiente procedural suave (ruído filtrado com LFO lento)
        if wind_level > 0.001 {
            state.wind_lfo_phase = (state.wind_lfo_phase + dt * 0.16) % 1.0;
            let gust = 0.55 + 0.45 * (state.wind_lfo_phase * TAU).sin();
            state.wind_lpf = state.wind_lpf * 0.985 + noise * 0.015;
            mix += state.wind_lpf * gust * wind_level * 0.14;
        }

        let mut i = 0;
        while i < state.voices.len() {
            let v = &mut state.voices[i];
            if v.delay > 0.0 {
                v.delay -= dt;
                i += 1;
                continue;
            }
            if v.elapsed >= v.duration {
                state.voices.swap_remove(i);
                continue;
            }

            let t = (v.elapsed / v.duration).clamp(0.0, 1.0);
            let env = (1.0 - t) * (1.0 - t);
            let attack = (v.elapsed / 0.006).min(1.0);
            let freq = v.freq_start + (v.freq_end - v.freq_start) * t;
            v.phase = (v.phase + freq * dt) % 1.0;
            let p = v.phase;

            let raw = match v.wave {
                WaveKind::Sine => (p * TAU).sin(),
                WaveKind::Triangle => 1.0 - 4.0 * (p - 0.5).abs(),
                WaveKind::Saw => 2.0 * p - 1.0,
                WaveKind::Noise => noise,
                WaveKind::ThumpNoise => (p * TAU).sin() * 0.68 + noise * 0.32,
            };

            mix += raw * v.gain * env * attack;
            v.elapsed += dt;
            i += 1;
        }

        (mix * master_vol).tanh()
    }

    fn render_buffer_f32(
        data: &mut [f32],
        channels: usize,
        sample_rate: f32,
        mixer: &Arc<Mutex<MixerState>>,
        vol_bits: &Arc<AtomicU32>,
        wind_bits: &Arc<AtomicU32>,
    ) {
        let vol = f32::from_bits(vol_bits.load(Ordering::Relaxed));
        let wind = f32::from_bits(wind_bits.load(Ordering::Relaxed));
        let dt = 1.0 / sample_rate.max(8000.0);
        let Ok(mut state) = mixer.lock() else {
            data.fill(0.0);
            return;
        };
        for frame in data.chunks_mut(channels.max(1)) {
            let s = Self::next_sample(&mut state, dt, vol, wind);
            for out in frame.iter_mut() {
                *out = s;
            }
        }
    }

    fn render_buffer_i16(
        data: &mut [i16],
        channels: usize,
        sample_rate: f32,
        mixer: &Arc<Mutex<MixerState>>,
        vol_bits: &Arc<AtomicU32>,
        wind_bits: &Arc<AtomicU32>,
    ) {
        let vol = f32::from_bits(vol_bits.load(Ordering::Relaxed));
        let wind = f32::from_bits(wind_bits.load(Ordering::Relaxed));
        let dt = 1.0 / sample_rate.max(8000.0);
        let Ok(mut state) = mixer.lock() else {
            data.fill(0);
            return;
        };
        for frame in data.chunks_mut(channels.max(1)) {
            let s = (Self::next_sample(&mut state, dt, vol, wind).clamp(-1.0, 1.0) * 32767.0) as i16;
            for out in frame.iter_mut() {
                *out = s;
            }
        }
    }

    fn render_buffer_u16(
        data: &mut [u16],
        channels: usize,
        sample_rate: f32,
        mixer: &Arc<Mutex<MixerState>>,
        vol_bits: &Arc<AtomicU32>,
        wind_bits: &Arc<AtomicU32>,
    ) {
        let vol = f32::from_bits(vol_bits.load(Ordering::Relaxed));
        let wind = f32::from_bits(wind_bits.load(Ordering::Relaxed));
        let dt = 1.0 / sample_rate.max(8000.0);
        let Ok(mut state) = mixer.lock() else {
            data.fill(32768);
            return;
        };
        for frame in data.chunks_mut(channels.max(1)) {
            let s = ((Self::next_sample(&mut state, dt, vol, wind).clamp(-1.0, 1.0) * 0.5 + 0.5)
                * 65535.0) as u16;
            for out in frame.iter_mut() {
                *out = s;
            }
        }
    }

    pub fn set_volume(&self, volume: f32) {
        self.master_volume_bits
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_ambient_wind(&self, level: f32) {
        self.wind_level_bits
            .store(level.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn play(&self, cue: AudioCue) {
        let Ok(mut state) = self.mixer.lock() else {
            return;
        };
        match cue {
            AudioCue::Footstep => {
                let jitter = state.next_noise() * 14.0;
                state.push_voice(ActiveVoice::new(
                    WaveKind::ThumpNoise,
                    125.0 + jitter,
                    58.0,
                    0.07,
                    0.0,
                    0.16,
                ));
            }
            AudioCue::Jump => {
                state.push_voice(ActiveVoice::new(WaveKind::Triangle, 190.0, 340.0, 0.14, 0.0, 0.22));
            }
            AudioCue::Attack => {
                state.push_voice(ActiveVoice::new(WaveKind::Noise, 950.0, 220.0, 0.13, 0.0, 0.24));
                state.push_voice(ActiveVoice::new(WaveKind::Triangle, 320.0, 110.0, 0.11, 0.0, 0.20));
            }
            AudioCue::Hit => {
                state.push_voice(ActiveVoice::new(WaveKind::ThumpNoise, 190.0, 62.0, 0.14, 0.0, 0.34));
                state.push_voice(ActiveVoice::new(WaveKind::Saw, 260.0, 120.0, 0.08, 0.0, 0.18));
            }
            AudioCue::EnemyAlert => {
                state.push_voice(ActiveVoice::new(WaveKind::Saw, 310.0, 480.0, 0.14, 0.0, 0.18));
            }
            AudioCue::EnemyAttack => {
                state.push_voice(ActiveVoice::new(WaveKind::Saw, 210.0, 95.0, 0.16, 0.0, 0.24));
            }
            AudioCue::PlayerHit => {
                state.push_voice(ActiveVoice::new(WaveKind::ThumpNoise, 150.0, 52.0, 0.18, 0.0, 0.36));
            }
            AudioCue::EnemyDeath => {
                state.push_voice(ActiveVoice::new(WaveKind::Saw, 260.0, 75.0, 0.28, 0.0, 0.24));
                state.push_voice(ActiveVoice::new(WaveKind::Noise, 420.0, 90.0, 0.24, 0.02, 0.18));
            }
            AudioCue::PlayerDeath => {
                state.push_voice(ActiveVoice::new(WaveKind::Sine, 280.0, 140.0, 0.28, 0.0, 0.28));
                state.push_voice(ActiveVoice::new(WaveKind::Sine, 210.0, 80.0, 0.42, 0.18, 0.30));
            }
            AudioCue::ItemPickup => {
                state.push_voice(ActiveVoice::new(WaveKind::Sine, 587.3, 880.0, 0.12, 0.0, 0.22));
                state.push_voice(ActiveVoice::new(WaveKind::Sine, 880.0, 1174.6, 0.15, 0.07, 0.20));
            }
            AudioCue::LevelUp => {
                let notes = [440.0, 554.37, 659.25, 880.0];
                for (idx, freq) in notes.iter().enumerate() {
                    state.push_voice(ActiveVoice::new(
                        WaveKind::Triangle,
                        *freq,
                        *freq * 1.01,
                        0.22,
                        idx as f32 * 0.075,
                        0.26,
                    ));
                }
            }
            AudioCue::QuestAccept => {
                state.push_voice(ActiveVoice::new(WaveKind::Triangle, 440.0, 440.0, 0.14, 0.0, 0.22));
                state.push_voice(ActiveVoice::new(WaveKind::Triangle, 659.25, 659.25, 0.22, 0.09, 0.24));
            }
            AudioCue::QuestComplete => {
                let notes = [523.25, 659.25, 783.99, 1046.5];
                for (idx, freq) in notes.iter().enumerate() {
                    state.push_voice(ActiveVoice::new(
                        WaveKind::Sine,
                        *freq,
                        *freq,
                        0.24,
                        idx as f32 * 0.08,
                        0.26,
                    ));
                }
            }
            AudioCue::InventoryToggle => {
                state.push_voice(ActiveVoice::new(WaveKind::Triangle, 380.0, 540.0, 0.08, 0.0, 0.16));
            }
            AudioCue::MinimapToggle => {
                state.push_voice(ActiveVoice::new(WaveKind::Sine, 460.0, 620.0, 0.08, 0.0, 0.16));
            }
            AudioCue::UiClick => {
                state.push_voice(ActiveVoice::new(WaveKind::Sine, 660.0, 480.0, 0.05, 0.0, 0.16));
            }
        }
    }
}
