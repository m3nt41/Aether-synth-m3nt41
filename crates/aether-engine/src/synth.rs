use crate::dsp::sine;
use crate::model::{finite, note_hz, Filter, Glide, Param as P, Patch, Wave};
use std::f32::consts::TAU;

pub const MAX_VOICES: usize = 32;
const MAX_HELD: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone, Copy)]
pub struct Envelope {
    stage: Stage,
    level: f32,
    step: f32,
}
impl Default for Envelope {
    fn default() -> Self {
        Self {
            stage: Stage::Idle,
            level: 0.0,
            step: 0.0,
        }
    }
}
impl Envelope {
    pub fn attack(&mut self) {
        self.stage = Stage::Attack;
    }
    pub fn release(&mut self, seconds: f32, rate: f32) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
            self.step = self.level / (seconds * rate).max(1.0);
        }
    }
    pub fn active(&self) -> bool {
        self.stage != Stage::Idle
    }
    pub fn sample(&mut self, patch: &Patch, rate: f32) -> f32 {
        let sustain = patch.get(P::Sustain);
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level += (rate * patch.get(P::Attack)).recip();
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                self.level -= (1.0 - sustain).max(0.0001) / (rate * patch.get(P::Decay));
                if self.level <= sustain {
                    self.level = sustain;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.level += 0.01 * (sustain - self.level),
            Stage::Release => {
                self.level -= self.step;
                if self.level <= 0.000_001 {
                    *self = Self::default();
                }
            }
        }
        self.level
    }
}

fn wrap(phase: f32) -> f32 {
    phase - phase.floor()
}

fn blep(phase: f32, delta: f32) -> f32 {
    if phase < delta {
        let x = phase / delta;
        x + x - x * x - 1.0
    } else if phase > 1.0 - delta {
        let x = (phase - 1.0) / delta;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

fn blamp(phase: f32, delta: f32) -> f32 {
    let distance = phase.min(1.0 - phase);
    if distance < delta {
        let height = 1.0 - distance / delta;
        (delta / 3.0) * height * height * height
    } else {
        0.0
    }
}

#[derive(Clone, Copy)]
struct Osc {
    phase: f32,
    rng: u32,
    pink: [f32; 3],
}
impl Osc {
    fn new(seed: u32) -> Self {
        Self {
            phase: (seed % 997) as f32 / 997.0,
            rng: seed | 1,
            pink: [0.0; 3],
        }
    }
    fn noise(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 * (2.0 / 16_777_216.0) - 1.0
    }
    fn sample(&mut self, wave: Wave, delta: f32, modulation: f32) -> f32 {
        let delta = delta.clamp(0.000_001, 0.45);
        let phase = wrap(self.phase + modulation);
        self.phase = wrap(self.phase + delta);
        match wave {
            Wave::Sine => sine(phase),
            Wave::Triangle => {
                let naive = 1.0 - 4.0 * (phase - 0.5).abs();
                naive + 4.0 * (blamp(phase, delta) - blamp(wrap(phase + 0.5), delta))
            }
            Wave::Saw => 2.0 * phase - 1.0 - blep(phase, delta),
            Wave::Square => {
                let base = if phase < 0.5 { 1.0 } else { -1.0 };
                base + blep(phase, delta) - blep(wrap(phase + 0.5), delta)
            }
            Wave::White => self.noise() * 0.76,
            Wave::Pink => {
                let white = self.noise();
                self.pink[0] = 0.99765 * self.pink[0] + white * 0.099_046;
                self.pink[1] = 0.963 * self.pink[1] + white * 0.296_516_4;
                self.pink[2] = 0.57 * self.pink[2] + white * 1.052_691_3;
                (self.pink.iter().sum::<f32>() + white * 0.1848) * 0.17
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Svf {
    ic1: f32,
    ic2: f32,
}
impl Svf {
    fn sample(&mut self, input: f32, g: f32, damping: f32, norm: f32, mode: Filter) -> f32 {
        let diff = input - self.ic2;
        let band = (self.ic1 + g * diff) * norm;
        let low = self.ic2 + g * band;
        self.ic1 = 2.0 * band - self.ic1;
        self.ic2 = 2.0 * low - self.ic2;
        match mode {
            Filter::Low => low,
            Filter::High => input - damping * band - low,
            Filter::Band => band,
        }
    }
}

#[derive(Clone, Copy)]
struct Voice {
    id: u32,
    age: u64,
    velocity: f32,
    gate: bool,
    gate_samples: u32,
    release_pending: bool,
    env: Envelope,
    a: [Osc; 4],
    b: [Osc; 4],
    sub: Osc,
    fm: Osc,
    filter: [Svf; 2],
    pitch: f32,
    from: f32,
    target: f32,
    from_hz: f32,
    target_hz: f32,
    glide_position: f32,
    pitch_env: f32,
    drift: f32,
    last: [f32; 2],
    residual: [f32; 2],
}
impl Voice {
    fn new(seed: u32) -> Self {
        Self {
            id: 0,
            age: 0,
            velocity: 0.0,
            gate: false,
            gate_samples: 0,
            release_pending: false,
            env: Envelope::default(),
            a: std::array::from_fn(|i| Osc::new(seed.wrapping_mul(1637 + 139 * i as u32))),
            b: std::array::from_fn(|i| Osc::new(seed.wrapping_mul(3853 + 233 * i as u32))),
            sub: Osc::new(seed + 239),
            fm: Osc::new(seed + 541),
            filter: [Svf::default(); 2],
            pitch: 60.0,
            from: 60.0,
            target: 60.0,
            from_hz: note_hz(60),
            target_hz: note_hz(60),
            glide_position: 1.0,
            pitch_env: 0.0,
            drift: (seed % 97) as f32 / 97.0,
            last: [0.0; 2],
            residual: [0.0; 2],
        }
    }
    fn release(&mut self, patch: &Patch, rate: f32) {
        self.gate = false;
        self.gate_samples = 0;
        self.release_pending = false;
        self.env.release(patch.get(P::Release), rate);
    }
    fn start(&mut self, held: Held, age: u64, from: f32, retrigger: bool, gate_samples: u32) {
        self.id = held.id;
        self.age = age;
        self.velocity = held.velocity.sqrt();
        self.gate = true;
        self.gate_samples = gate_samples;
        self.release_pending = false;
        self.pitch = from;
        self.from = from;
        self.target = f32::from(held.note);
        self.from_hz = 440.0 * ((from - 69.0) / 12.0).exp2();
        self.target_hz = note_hz(held.note);
        self.glide_position = if self.from == self.target { 1.0 } else { 0.0 };
        if retrigger {
            self.residual = self.last;
            self.last = [0.0; 2];
            self.filter = [Svf::default(); 2];
            self.env = Envelope::default();
            self.env.attack();
            self.pitch_env = 1.0;
        }
    }
}

#[derive(Clone, Copy)]
struct Held {
    id: u32,
    note: u8,
    velocity: f32,
    down: bool,
}

pub(crate) struct Synth {
    rate: f32,
    minimum_gate_samples: u32,
    voices: [Voice; MAX_VOICES],
    held: [Option<Held>; MAX_HELD],
    active_bits: u32,
    residual_bits: u32,
    age: u64,
    last_pitch: Option<f32>,
    sustained: bool,
    bend: f32,
    bend_goal: f32,
    lfo_phase: f32,
    drift_phase: f32,
    arp_clock: f64,
    arp_pitch: f32,
    patch: Patch,
    settings: Patch,
    clock: u8,
    filter_g: f32,
    damping: f32,
    filter_norm: f32,
    unison_coefficients: (usize, f32, f32),
    detune: [f32; 4],
    pans: [[f32; 2]; 4],
}
impl Synth {
    pub fn new(rate: f32, patch: Patch, seed: u32, minimum_gate_samples: u32) -> Self {
        Self {
            rate,
            minimum_gate_samples,
            voices: std::array::from_fn(|i| Voice::new(seed + i as u32 + 1)),
            held: [None; MAX_HELD],
            active_bits: 0,
            residual_bits: 0,
            age: 0,
            last_pitch: None,
            sustained: false,
            bend: 0.0,
            bend_goal: 0.0,
            lfo_phase: 0.0,
            drift_phase: 0.0,
            arp_clock: 0.0,
            arp_pitch: 0.0,
            patch,
            settings: patch,
            clock: 0,
            filter_g: 0.0,
            damping: 1.0,
            filter_norm: 1.0,
            unison_coefficients: (0, 0.0, 0.0),
            detune: [1.0; 4],
            pans: [[0.707; 2]; 4],
        }
    }
    pub fn patch(&mut self, target: Patch) {
        if target.mono != self.settings.mono {
            self.panic();
        }
        if self.active() == 0 {
            self.patch = target;
        }
        self.settings = target;
    }
    pub fn param(&mut self, param: P, value: f32) {
        self.settings.set(param, value);
    }
    pub fn bend(&mut self, bend: f32) {
        self.bend_goal = finite(bend, -24.0, 24.0, 0.0);
    }
    pub fn active(&self) -> usize {
        self.active_bits.count_ones() as usize
    }
    pub fn last_age(&self) -> Option<(bool, u64, usize)> {
        let mut active = self.active_bits;
        let mut oldest = None;
        while active != 0 {
            let index = active.trailing_zeros() as usize;
            active &= active - 1;
            let voice = &self.voices[index];
            let candidate = (voice.gate, voice.age, index);
            oldest = Some(oldest.map_or(candidate, |previous| candidate.min(previous)));
        }
        oldest
    }
    pub fn kill_voice(&mut self, index: usize) {
        if let Some(voice) = self.voices.get_mut(index) {
            if self.active_bits & (1 << index) != 0 {
                voice.residual = voice.last;
                self.residual_bits |= 1 << index;
            }
            voice.env = Envelope::default();
            voice.gate = false;
            voice.gate_samples = 0;
            voice.release_pending = false;
            voice.last = [0.0; 2];
            self.active_bits &= !(1 << index);
        }
    }
    pub fn on(&mut self, note: u8, velocity: f32, id: u32, age: u64) {
        if self.held.iter().flatten().any(|held| held.id == id) {
            return;
        }
        let held = Held {
            id,
            note: note.min(127),
            velocity: finite(velocity, 0.01, 1.0, 0.8),
            down: true,
        };
        let slot = if let Some(slot) = self.held.iter().position(Option::is_none) {
            slot
        } else if let Some((slot, retired)) = self
            .held
            .iter()
            .enumerate()
            .find_map(|(slot, note)| note.filter(|note| !note.down).map(|note| (slot, note)))
        {
            // Retire an older sustained note instead of dropping new input.
            self.forget_held(slot);
            for voice in &mut self.voices {
                if voice.gate && voice.id == retired.id {
                    voice.release(&self.patch, self.rate);
                }
            }
            MAX_HELD - 1
        } else {
            return;
        };
        let legato = self.held.iter().any(Option::is_some);
        if !legato {
            self.arp_clock = 0.0;
            self.arp_pitch = 0.0;
        }
        self.held[slot] = Some(held);
        self.age = age;
        let index = if self.settings.mono {
            0
        } else {
            self.voices
                .iter()
                .position(|v| !v.env.active())
                .or_else(|| self.last_age().map(|(_, _, i)| i))
                .unwrap_or(0)
        };
        if self.active_bits == 0 {
            self.clock = 0;
        }
        self.active_bits |= 1 << index;
        let voice = &mut self.voices[index];
        let connect = self.settings.mono && legato && voice.env.active() && voice.gate;
        let glide = self.settings.get(P::GlideTime) > 0.0
            && match self.settings.glide {
                Glide::Off => false,
                Glide::Legato => legato,
                Glide::Always => true,
            };
        let reference = if voice.env.active() {
            Some(voice.pitch)
        } else {
            self.last_pitch
        };
        let from = if glide {
            reference.unwrap_or(f32::from(held.note))
        } else {
            f32::from(held.note)
        };
        self.last_pitch = Some(f32::from(held.note));
        voice.start(held, age, from, !connect, self.minimum_gate_samples);
        if !connect {
            self.residual_bits |= 1 << index;
        }
    }
    pub fn off(&mut self, id: u32) {
        let Some(index) = self
            .held
            .iter()
            .position(|slot| slot.is_some_and(|held| held.id == id))
        else {
            return;
        };
        if self.sustained {
            if let Some(held) = &mut self.held[index] {
                held.down = false;
            }
            return;
        }
        self.forget_held(index);
        if self.settings.mono && self.voices[0].id == id {
            let voice = &mut self.voices[0];
            if let Some(last) = self.held.iter().rev().flatten().next() {
                let from = if self.settings.glide == Glide::Off {
                    f32::from(last.note)
                } else {
                    voice.pitch
                };
                let retrigger = !voice.env.active();
                voice.start(*last, self.age, from, retrigger, self.minimum_gate_samples);
                self.active_bits |= 1;
                if retrigger {
                    self.residual_bits |= 1;
                }
                self.last_pitch = Some(f32::from(last.note));
                return;
            }
        }
        for voice in &mut self.voices {
            if voice.gate && voice.id == id {
                if voice.gate_samples == 0 {
                    voice.release(&self.patch, self.rate);
                } else {
                    voice.release_pending = true;
                }
            }
        }
    }
    fn forget_held(&mut self, index: usize) {
        self.held.copy_within(index + 1.., index);
        self.held[MAX_HELD - 1] = None;
    }
    pub fn sustain(&mut self, down: bool) {
        self.sustained = down;
        if !down {
            while let Some(held) = self.held.iter().flatten().find(|held| !held.down).copied() {
                self.off(held.id);
            }
        }
    }
    pub fn panic(&mut self) {
        self.held.fill(None);
        self.sustained = false;
        for index in 0..MAX_VOICES {
            self.kill_voice(index);
        }
    }
    pub fn silence(&mut self) {
        self.panic();
        self.residual_bits = 0;
        self.last_pitch = None;
        self.bend = 0.0;
        self.bend_goal = 0.0;
    }
    pub fn release_all(&mut self) {
        self.held.fill(None);
        self.sustained = false;
        for voice in &mut self.voices {
            if voice.gate {
                voice.release(&self.patch, self.rate);
            }
        }
    }

    pub fn sample(&mut self, bpm: f32) -> [f32; 2] {
        if self.active_bits | self.residual_bits == 0 {
            return [0.0; 2];
        }
        let rate = self.rate;
        let count = usize::from(self.settings.unison);
        self.lfo_phase = wrap(self.lfo_phase + self.patch.get(P::LfoRate) / rate);
        self.drift_phase = wrap(self.drift_phase + 0.097 / rate);
        let lfo = sine(self.lfo_phase);
        self.bend += 0.006 * (self.bend_goal - self.bend);
        self.clock = (self.clock + 1) & 15;
        if self.clock == 1 {
            for i in 0..self.patch.values.len() {
                self.patch.values[i] += 0.065 * (self.settings.values[i] - self.patch.values[i]);
            }
            let cutoff = (self.patch.get(P::Cutoff) * (lfo * self.patch.get(P::LfoFilter)).exp2())
                .clamp(20.0, rate * 0.42);
            self.filter_g = (std::f32::consts::PI * cutoff / rate).tan();
            self.damping = 1.9 - 1.78 * self.patch.get(P::Resonance);
            self.filter_norm = (1.0 + self.filter_g * (self.filter_g + self.damping)).recip();
        }
        if self.clock == 1 || count != self.unison_coefficients.0 {
            let detune = self.patch.get(P::Detune);
            let spread = self.patch.get(P::Spread);
            if self.unison_coefficients != (count, detune, spread) {
                self.unison_coefficients = (count, detune, spread);
                for i in 0..count {
                    let position = if count == 1 {
                        0.0
                    } else {
                        2.0 * i as f32 / (count - 1) as f32 - 1.0
                    };
                    self.detune[i] = (position * detune / 1200.0).exp2();
                    let angle = (1.0 + position * spread) * TAU / 8.0;
                    self.pans[i] = [angle.cos(), angle.sin()];
                }
            }
        }
        let p = &self.patch;
        let mut output = [0.0; 2];
        let mut amp = 1.0 - (1.0 + lfo) * 0.5 * p.get(P::LfoAmp);
        if self.settings.get(P::Arp) >= 0.5 {
            let division = f64::from(self.settings.get(P::ArpBeats));
            let phrase = [0.0, 12.0, 7.0, 19.0, 12.0, 24.0, 19.0, 7.0];
            let step = self.arp_clock / division;
            let goal = phrase[step as usize % phrase.len()];
            self.arp_pitch += 0.012 * (goal - self.arp_pitch);
            let fraction = step.fract() as f32;
            amp *= (fraction * 28.0).min(1.0) * ((1.0 - fraction) * 9.0).min(1.0);
            self.arp_clock = (self.arp_clock + f64::from(bpm) / (60.0 * f64::from(rate)))
                .rem_euclid(division * phrase.len() as f64);
        } else {
            self.arp_pitch = 0.0;
        }
        let pan = lfo * p.get(P::LfoPan);
        let shared_pitch = self.bend + lfo * p.get(P::LfoPitch) + self.arp_pitch;
        let pitch_decay = 1.0 - 4.0 / (rate * p.get(P::PitchDecay));
        let glide_step = (p.get(P::GlideTime) * rate).max(1.0).recip();
        let inverse_rate = rate.recip();
        let inverse_unison = (count as f32).recip();
        let position_gain = [1.0 - pan.max(0.0), 1.0 + pan.min(0.0)];
        let mut sounding = self.active_bits | self.residual_bits;
        while sounding != 0 {
            let index = sounding.trailing_zeros() as usize;
            let bit = 1 << index;
            sounding &= !bit;
            let voice = &mut self.voices[index];
            if self.residual_bits & bit != 0 {
                for (sample, residual) in output.iter_mut().zip(&mut voice.residual) {
                    *sample += *residual;
                    *residual *= 0.992;
                    if residual.abs() < 0.000_001 {
                        *residual = 0.0;
                    }
                }
                if voice.residual == [0.0; 2] {
                    self.residual_bits &= !bit;
                }
            }
            if !voice.env.active() {
                continue;
            }
            let gain = voice.env.sample(p, rate) * voice.velocity * amp * 0.20;
            // A short tap can arrive with its note-off in the same audio callback.
            if voice.gate_samples != 0 {
                voice.gate_samples -= 1;
                if voice.gate_samples == 0 && voice.release_pending {
                    voice.release(p, rate);
                }
            }
            if !voice.env.active() {
                self.active_bits &= !bit;
                voice.gate = false;
                continue;
            }
            voice.glide_position = (voice.glide_position + glide_step).min(1.0);
            let t = voice.glide_position;
            // Semitone interpolation gives an exponential curve in Hz.
            let glide_hz = if t >= 1.0 {
                voice.target_hz
            } else if self.settings.linear {
                voice.from_hz + (voice.target_hz - voice.from_hz) * t
            } else {
                440.0 * ((voice.from + (voice.target - voice.from) * t - 69.0) / 12.0).exp2()
            };
            voice.pitch = if t >= 1.0 {
                voice.target
            } else if self.settings.linear {
                69.0 + 12.0 * (glide_hz / 440.0).log2()
            } else {
                voice.from + (voice.target - voice.from) * t
            };
            let drift = sine(self.drift_phase + voice.drift) * p.get(P::Drift);
            let frequency = glide_hz
                * ((shared_pitch + drift + voice.pitch_env * p.get(P::PitchEnv)) / 12.0).exp2();
            voice.pitch_env *= pitch_decay;
            let delta = frequency * inverse_rate;
            let fm = if p.get(P::Fm) > 0.001 {
                voice.fm.sample(Wave::Sine, delta * p.get(P::FmRatio), 0.0) * p.get(P::Fm) / TAU
            } else {
                0.0
            };
            let sub = voice.sub.sample(Wave::Sine, delta * 0.5, 0.0) * p.get(P::Sub) * 0.6;
            let mut signal = [sub; 2];
            let mix = p.get(P::OscMix);
            for i in 0..count {
                let a = voice.a[i].sample(self.settings.wave_a, delta * self.detune[i], fm);
                let b = voice.b[i].sample(
                    self.settings.wave_b,
                    delta * self.detune[count - 1 - i] * 1.0023,
                    0.0,
                );
                let value = (a + (b - a) * mix) * inverse_unison;
                for (channel, sample) in signal.iter_mut().enumerate() {
                    *sample += value * self.pans[i][channel];
                }
            }
            for (channel, (out, sample)) in output.iter_mut().zip(signal).enumerate() {
                voice.last[channel] = voice.filter[channel].sample(
                    sample,
                    self.filter_g,
                    self.damping,
                    self.filter_norm,
                    self.settings.filter,
                ) * gain
                    * position_gain[channel];
                *out += voice.last[channel];
            }
        }
        output
    }
}
