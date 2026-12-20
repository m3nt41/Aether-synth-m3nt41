use crate::dsp::sine;
use crate::model::{Param as P, Patch};
use std::f32::consts::TAU;

struct DelayLine {
    samples: Vec<f32>,
    write: usize,
    valid: usize,
}
impl DelayLine {
    fn new(size: usize) -> Self {
        Self {
            samples: vec![0.0; size.max(4)],
            write: 0,
            valid: 0,
        }
    }
    fn read(&self, ago: f32) -> f32 {
        let ago = ago.clamp(1.0, (self.samples.len() - 2) as f32);
        let offset = ago as usize;
        let delta = ago - offset as f32;
        if offset > self.valid {
            return 0.0;
        }
        let len = self.samples.len();
        let i = if self.write >= offset {
            self.write - offset
        } else {
            self.write + len - offset
        };
        let j = if i == 0 {
            self.samples.len() - 1
        } else {
            i - 1
        };
        let next = if offset < self.valid {
            self.samples[j]
        } else {
            0.0
        };
        self.samples[i] + (next - self.samples[i]) * delta
    }
    fn fixed_tap(&self) -> f32 {
        let ago = self.samples.len() - 2;
        if self.valid < ago {
            return 0.0;
        }
        let i = if self.write >= ago {
            self.write - ago
        } else {
            self.write + 2
        };
        self.samples[i]
    }
    fn push(&mut self, sample: f32) {
        self.samples[self.write] = sample;
        self.valid = (self.valid + 1).min(self.samples.len());
        self.write += 1;
        if self.write == self.samples.len() {
            self.write = 0;
        }
    }
    fn clear(&mut self) {
        self.valid = 0;
    }
}

struct Shifter {
    buffer: DelayLine,
    phase: f32,
    window: f32,
}
impl Shifter {
    fn new(rate: f32) -> Self {
        let window = rate * 0.049;
        Self {
            buffer: DelayLine::new(window as usize + 5),
            phase: 0.0,
            window,
        }
    }
    fn octave(&mut self, input: f32) -> f32 {
        let p = self.phase;
        let other = (p + 0.5).fract();
        let window = (1.0 - sine(p + 0.25)) * 0.5;
        let a = self.buffer.read(2.0 + (1.0 - p) * self.window);
        let b = self.buffer.read(2.0 + (1.0 - other) * self.window);
        self.buffer.push(input);
        self.phase = (p + self.window.recip()).fract();
        window * a + (1.0 - window) * b
    }
}

pub(crate) struct Effects {
    rate: f32,
    target: Patch,
    smooth: Patch,
    mix: f32,
    freeze: f32,
    delay: [DelayLine; 2],
    chorus: [DelayLine; 2],
    taps: [DelayLine; 4],
    shifter: Shifter,
    lfo: f32,
    echo_time: f32,
    phaser: [[f32; 4]; 2],
    damp: [f32; 4],
    lp: [f32; 2],
    delay_lp: [f32; 2],
    shifted_hp: f32,
    cutoff: f32,
    clock: u8,
    awake: u32,
}
impl Effects {
    pub fn new(rate: f32, patch: Patch) -> Self {
        Self {
            rate,
            target: patch,
            smooth: patch,
            mix: 0.0,
            freeze: 0.0,
            delay: std::array::from_fn(|_| DelayLine::new((rate * 3.45) as usize + 5)),
            chorus: std::array::from_fn(|_| DelayLine::new((rate * 0.040) as usize + 5)),
            taps: std::array::from_fn(|i| {
                DelayLine::new((rate * [0.0397, 0.0539, 0.0713, 0.0917][i]) as usize + 5)
            }),
            shifter: Shifter::new(rate),
            lfo: 0.0,
            echo_time: rate * 0.5,
            phaser: [[0.0; 4]; 2],
            damp: [0.0; 4],
            lp: [0.0; 2],
            delay_lp: [0.0; 2],
            shifted_hp: 0.0,
            cutoff: 0.5,
            clock: 0,
            awake: 0,
        }
    }
    pub fn patch(&mut self, patch: Patch) {
        self.target = patch;
    }
    pub fn param(&mut self, param: P, value: f32) {
        self.target.set(param, value);
    }
    pub fn thaw(&mut self) {
        self.target.freeze = false;
    }
    pub fn reset(&mut self) {
        for line in self
            .delay
            .iter_mut()
            .chain(&mut self.chorus)
            .chain(&mut self.taps)
        {
            line.clear();
        }
        self.shifter.buffer.clear();
        self.lp = [0.0; 2];
        self.delay_lp = [0.0; 2];
        self.damp = [0.0; 4];
        self.phaser = [[0.0; 4]; 2];
        self.shifted_hp = 0.0;
        self.freeze = 0.0;
        self.awake = 0;
    }
    pub fn sample(&mut self, input: [f32; 2], bpm: f32) -> [f32; 2] {
        if input[0].abs().max(input[1].abs()) > 0.000_001 {
            self.awake = (self.rate * 36.0) as u32;
        }
        if self.awake == 0 {
            return input;
        }
        if !self.target.freeze {
            self.awake -= 1;
        }
        self.clock = (self.clock + 1) & 15;
        if self.clock == 1 {
            for i in P::Reverb as usize..self.smooth.values.len() {
                self.smooth.values[i] += 0.031 * (self.target.values[i] - self.smooth.values[i]);
            }
            let cutoff = self.smooth.get(P::OutCutoff);
            self.cutoff = 1.0 - (-TAU * cutoff / self.rate).exp();
        }
        let p = &self.smooth;
        let mix_goal = if self.target.bypass {
            0.0
        } else {
            p.get(P::FxMix)
        };
        self.mix += 0.002 * (mix_goal - self.mix);
        if self.mix < 0.000_001 && self.target.bypass {
            return input;
        }
        self.freeze += 0.0009 * (f32::from(u8::from(self.target.freeze)) - self.freeze);
        if self.target.freeze && self.freeze > 0.999_9 {
            self.freeze = 1.0;
        }
        self.lfo = (self.lfo + 0.31 / self.rate).fract();
        let lfo = sine(self.lfo);
        let tremolo = if p.get(P::Tremolo) > 0.0001 {
            sine(self.lfo * 12.0)
        } else {
            0.0
        };
        let delay_target = (self.rate * 60.0 / bpm) * p.get(P::DelayBeats);
        self.echo_time += 0.00011 * (delay_target - self.echo_time);

        let mut signal = input;
        let mut echoes = [0.0; 2];
        for (i, sample) in signal.iter_mut().enumerate() {
            let drive = 1.0 + p.get(P::Drive) * 4.0;
            *sample = *sample * drive / (1.0 + (*sample * (drive - 1.0)).abs());
            let swing = if i == 0 { lfo } else { -lfo };
            let chorus = self.chorus[i].read(self.rate * (0.017 + 0.0048 * swing));
            self.chorus[i].push(*sample);
            *sample += (chorus - *sample) * p.get(P::Chorus) * 0.5;
            if p.get(P::Phaser) > 0.0001 {
                let coefficient = 0.48 + 0.45 * swing;
                let mut phased = *sample;
                for memory in &mut self.phaser[i] {
                    let allpass = *memory - coefficient * phased;
                    *memory = phased + coefficient * allpass;
                    phased = allpass;
                }
                *sample += (phased - *sample) * p.get(P::Phaser) * 0.55;
            }
            *sample *= 1.0 - (0.5 + 0.5 * tremolo) * p.get(P::Tremolo);
            let echo = self.delay[i].read(self.echo_time);
            self.delay_lp[i] += 0.15 * (echo - self.delay_lp[i]);
            echoes[i] = self.delay_lp[i];
        }
        for i in 0..2 {
            let feedback = echoes[if self.target.ping_pong { 1 - i } else { i }];
            self.delay[i].push(signal[i] * p.get(P::Delay) + feedback * p.get(P::Feedback));
            signal[i] += echoes[i] * p.get(P::Delay);
        }

        let mut taps = [0.0; 4];
        for (i, tap) in taps.iter_mut().enumerate() {
            *tap = self.taps[i].fixed_tap();
            self.damp[i] += 0.27 * (*tap - self.damp[i]);
            *tap = self.damp[i] + (*tap - self.damp[i]) * self.freeze;
        }
        let sum = taps.iter().sum::<f32>() * 0.5;
        let send = p.get(P::Reverb);
        let shimmer_amount = p.get(P::Shimmer) * (1.0 - self.freeze);
        let shimmer_source = (taps[0] - taps[1] + taps[2] - taps[3]) * 0.25;
        let shimmer = if shimmer_amount > 0.0001 {
            let shifted = self.shifter.octave(shimmer_source);
            self.shifted_hp += 0.012 * (shifted - self.shifted_hp);
            (shifted - self.shifted_hp) * shimmer_amount * 0.09
        } else {
            0.0
        };
        let normal_feedback = (0.68 + p.get(P::Size) * 0.261) * (1.0 - shimmer_amount * 0.12);
        let feedback = normal_feedback + (1.0 - normal_feedback) * self.freeze;
        for i in 0..4 {
            let excitation = signal[i & 1] * (1.0 - self.freeze) * send * 0.31;
            self.taps[i].push(
                excitation
                    + feedback * (taps[i] - sum)
                    + if i & 1 == 0 { shimmer } else { -shimmer },
            );
        }
        signal[0] += (taps[0] - taps[1] + taps[2] - taps[3]) * send * 0.62;
        signal[1] += (taps[0] + taps[1] - taps[2] - taps[3]) * send * 0.62;
        let mid = (signal[0] + signal[1]) * 0.5;
        let side = (signal[0] - signal[1]) * 0.5 * p.get(P::Width);
        for (i, sample) in signal.iter_mut().enumerate() {
            let widened = mid + if i == 0 { side } else { -side };
            self.lp[i] += self.cutoff * (widened - self.lp[i]);
            *sample = input[i] + self.mix * (self.lp[i] - input[i]);
        }
        signal
    }
}

pub(crate) struct Limiter {
    gain: f32,
    relax: f32,
}
impl Limiter {
    pub fn new(rate: f32) -> Self {
        Self {
            gain: 1.0,
            relax: 1.0 - (-1.0 / (0.065 * rate)).exp(),
        }
    }
    pub fn sample(&mut self, mut stereo: [f32; 2]) -> [f32; 2] {
        let peak = stereo[0].abs().max(stereo[1].abs());
        let cap = 0.96;
        let desired = cap / peak.max(cap);
        self.gain = if desired < self.gain {
            desired
        } else {
            self.gain + self.relax * (desired - self.gain)
        };
        for sample in &mut stereo {
            *sample *= self.gain;
        }
        stereo
    }
}
