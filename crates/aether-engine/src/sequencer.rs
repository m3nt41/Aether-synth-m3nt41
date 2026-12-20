use crate::effects::{Effects, Limiter};
use crate::model::*;
use crate::synth::Synth;
use serde::Serialize;
use std::f32::consts::TAU;

const EPSILON: f64 = 1e-9;
const LIVE_MIN_GATE_MS: u32 = 20;
const AUDIO_CAPACITY: usize = MAX_AUDIO_SECONDS * 48_000;

struct Clip {
    notes: Vec<NoteEvent>,
    automation: Vec<Automation>,
    audio: Vec<[f32; 2]>,
    audio_bpm: f32,
    audio_rate: u32,
}
impl Clip {
    fn new(rate: u32) -> Self {
        Self {
            notes: Vec::with_capacity(MAX_EVENTS),
            automation: Vec::with_capacity(MAX_AUTOMATION),
            audio: Vec::with_capacity(AUDIO_CAPACITY),
            audio_bpm: 80.0,
            audio_rate: rate,
        }
    }
    fn clear(&mut self) {
        self.notes.clear();
        self.automation.clear();
        self.audio.clear();
    }
    fn load(&mut self, track: &Track, index: usize) {
        self.clear();
        let length = 64.0;
        for note in track.notes.iter().take(MAX_EVENTS) {
            if note.beat.is_finite()
                && note.duration.is_finite()
                && note.beat >= 0.0
                && note.beat < length
            {
                self.notes.push(NoteEvent {
                    note: note.note.min(127),
                    track: index as u8,
                    duration: note.duration.clamp(0.005, length),
                    velocity: finite(note.velocity, 0.01, 1.0, 0.8),
                    ..*note
                });
            }
        }
        for point in track.automation.iter().take(MAX_AUTOMATION) {
            if point.beat.is_finite() && point.beat >= 0.0 && point.beat < length {
                self.automation.push(Automation {
                    value: point.param.clamp(point.value),
                    ..*point
                });
            }
        }
        if let Some(audio) = &track.audio {
            self.audio_bpm = bpm(audio.bpm);
            self.audio_rate = audio.sample_rate.clamp(8_000, 192_000);
            self.audio.extend(
                audio
                    .frames
                    .iter()
                    .take(AUDIO_CAPACITY)
                    .map(|frame| frame.map(|value| finite(value, -1.0, 1.0, 0.0))),
            );
        }
        self.sort();
    }
    fn sort(&mut self) {
        self.notes
            .sort_unstable_by(|a, b| a.beat.total_cmp(&b.beat));
        self.automation
            .sort_unstable_by(|a, b| a.beat.total_cmp(&b.beat));
    }
    fn audio(&self, beat: f64) -> [f32; 2] {
        let frame = beat * 60.0 / f64::from(self.audio_bpm) * f64::from(self.audio_rate);
        let position = frame as usize;
        let Some(&a) = self.audio.get(position) else {
            return [0.0; 2];
        };
        let b = self.audio.get(position + 1).copied().unwrap_or([0.0; 2]);
        let mix = frame.fract() as f32;
        let edge = (position as f32 / 64.0)
            .min((self.audio.len() - 1 - position) as f32 / 64.0)
            .min(1.0);
        std::array::from_fn(|i| (a[i] + (b[i] - a[i]) * mix) * edge)
    }
}

#[derive(Clone, Copy, Serialize)]
pub struct TrackStatus {
    pub patch: Patch,
    pub bars: u8,
    pub mute: bool,
    pub solo: bool,
    pub volume: f32,
    pub pan: f32,
    pub notes: usize,
    pub automation: usize,
    pub audio_frames: usize,
    pub audio_bpm: f32,
    pub audio_rate: u32,
    pub undo: bool,
    pub level: f32,
}

#[derive(Clone, Copy)]
struct Playback {
    id: u32,
    end: f64,
}

struct Lane {
    patch: Patch,
    bars: u8,
    mute: bool,
    solo: bool,
    volume: f32,
    pan: f32,
    volume_smooth: f32,
    pan_smooth: f32,
    level: f32,
    audible: bool,
    clip: Clip,
    undo: Clip,
    can_undo: bool,
    audio_undo: bool,
    pending: [Option<Playback>; 128],
    next_off: f64,
    next_event: f64,
    note_index: usize,
    auto_index: usize,
    cycle: i64,
    synth: Synth,
    effects: Effects,
}
impl Lane {
    fn new(rate: u32, index: usize, track: &Track) -> Self {
        let mut clip = Clip::new(rate);
        clip.load(track, index);
        let patch = track.patch.sanitized();
        Self {
            patch,
            bars: bars(track.bars),
            mute: track.mute,
            solo: track.solo,
            volume: finite(track.volume, 0.0, 1.5, 0.82),
            pan: finite(track.pan, -1.0, 1.0, 0.0),
            volume_smooth: if track.mute {
                0.0
            } else {
                track.volume.clamp(0.0, 1.5)
            },
            pan_smooth: finite(track.pan, -1.0, 1.0, 0.0),
            level: 0.0,
            audible: !track.mute,
            clip,
            undo: Clip::new(rate),
            can_undo: false,
            audio_undo: false,
            pending: [None; 128],
            next_off: f64::INFINITY,
            next_event: f64::INFINITY,
            note_index: 0,
            auto_index: 0,
            cycle: -1,
            synth: Synth::new(rate as f32, patch, 1103 * (index as u32 + 1), 0),
            effects: Effects::new(rate as f32, patch),
        }
    }
    fn length(&self) -> f64 {
        f64::from(self.bars) * 4.0
    }
    fn status(&self) -> TrackStatus {
        TrackStatus {
            patch: self.patch,
            bars: self.bars,
            mute: self.mute,
            solo: self.solo,
            volume: self.volume,
            pan: self.pan,
            notes: self.clip.notes.len(),
            automation: self.clip.automation.len(),
            audio_frames: self.clip.audio.len(),
            audio_bpm: self.clip.audio_bpm,
            audio_rate: self.clip.audio_rate,
            undo: self.can_undo,
            level: self.level,
        }
    }
    fn patch(&mut self, patch: Patch) {
        self.patch = patch.sanitized();
        self.synth.patch(self.patch);
        self.effects.patch(self.patch);
    }
    fn param(&mut self, param: Param, value: f32) {
        self.synth.param(param, value);
        self.effects.param(param, value);
    }
    fn reset_cursor(&mut self, beat: f64) {
        self.next_event = f64::NEG_INFINITY;
        let local = (beat + EPSILON).rem_euclid(self.length());
        self.cycle = ((beat + EPSILON) / self.length()).floor() as i64;
        self.note_index = self
            .clip
            .notes
            .partition_point(|event| event.beat + EPSILON < local);
        self.auto_index = self
            .clip
            .automation
            .partition_point(|event| event.beat + EPSILON < local);
        // Restore automation values when joining an existing clip mid-cycle.
        for i in 0..self.auto_index {
            let point = self.clip.automation[i];
            self.param(point.param, point.value);
        }
    }
    fn stop(&mut self) {
        self.synth.release_all();
        self.pending.fill(None);
        self.next_off = f64::INFINITY;
        self.next_event = f64::INFINITY;
        self.cycle = -1;
    }
    fn sample(&mut self, beat: f64, playing: bool, bpm: f32) -> [f32; 2] {
        let dry = self.synth.sample(bpm);
        let mut signal = self.effects.sample(dry, bpm);
        if playing && !self.clip.audio.is_empty() {
            let recorded = self.clip.audio(beat.rem_euclid(self.length()));
            for (sample, audio) in signal.iter_mut().zip(recorded) {
                *sample += audio;
            }
        }
        let volume = if self.audible { self.volume } else { 0.0 };
        self.volume_smooth += 0.0035 * (volume - self.volume_smooth);
        self.pan_smooth += 0.0035 * (self.pan - self.pan_smooth);
        signal[0] *= self.volume_smooth * (1.0 - self.pan_smooth.max(0.0)).sqrt();
        signal[1] *= self.volume_smooth * (1.0 + self.pan_smooth.min(0.0)).sqrt();
        self.level = (self.level * 0.9998).max(signal[0].abs().max(signal[1].abs()));
        signal
    }
}

#[derive(Clone, Copy)]
struct HeldNote {
    id: u32,
    note: u8,
    velocity: f32,
    start: f64,
    down: bool,
}

#[derive(Clone, Copy, Serialize)]
pub struct TransportStatus {
    pub beat: f64,
    pub bpm: f32,
    pub playing: bool,
    pub metronome: bool,
    pub recording: Option<usize>,
    pub count_in: f64,
    pub record_mode: Option<RecordMode>,
    pub recording_audio_beats: f64,
    pub record_full: bool,
    pub copying: bool,
}
#[derive(Clone, Copy, Serialize)]
pub struct Status {
    pub transport: TransportStatus,
    pub live: Patch,
    pub tracks: [TrackStatus; TRACKS],
    pub volume: f32,
    pub voices: usize,
    pub polyphony: usize,
    pub peak: [f32; 2],
}

struct Recorder {
    track: usize,
    mode: RecordMode,
    grid: f64,
    started: bool,
    return_to_live: bool,
}

#[derive(Default)]
struct CutFade {
    last: [f32; 2],
    from: [f32; 2],
    remaining: u32,
}

impl CutFade {
    fn begin(&mut self, frames: u32) {
        self.from = self.last;
        self.remaining = if self.from == [0.0; 2] { 0 } else { frames };
    }

    fn sample(&mut self, mut signal: [f32; 2], frames: u32) -> [f32; 2] {
        if self.remaining != 0 {
            let gain = self.remaining as f32 / frames as f32;
            for (sample, from) in signal.iter_mut().zip(self.from) {
                *sample += (from - *sample) * gain;
            }
            self.remaining -= 1;
        }
        self.last = signal;
        signal
    }
}

pub struct Engine {
    rate: u32,
    beat: f64,
    bpm: f32,
    step: f64,
    playing: bool,
    metronome: bool,
    lanes: [Lane; TRACKS],
    live: Patch,
    monitor_track: usize,
    live_synth: Synth,
    live_fx: Effects,
    live_cut: CutFade,
    transport_cut: CutFade,
    volume: f32,
    master: f32,
    voice_limit: usize,
    voices: usize,
    age: u64,
    id: u32,
    limiter: Limiter,
    peak: [f32; 2],
    click_beat: i64,
    click_left: u32,
    accent: bool,
    recorder: Option<Recorder>,
    copy_audio: Option<(usize, usize)>,
    record_sustain: bool,
    take: Clip,
    held: [Option<HeldNote>; 128],
    record_full: bool,
}

impl Engine {
    pub fn new(rate: u32, project: &Project) -> Self {
        let rate = rate.clamp(8_000, 384_000);
        let live = project.live.sanitized();
        let bpm = bpm(project.bpm);
        let volume = finite(project.volume, 0.0, 1.0, 0.75);
        let mut engine = Self {
            rate,
            beat: 0.0,
            bpm,
            step: f64::from(bpm) / (60.0 * f64::from(rate)),
            playing: false,
            metronome: project.metronome,
            lanes: std::array::from_fn(|i| Lane::new(rate, i, &project.tracks[i])),
            live,
            monitor_track: LIVE,
            live_synth: Synth::new(
                rate as f32,
                live,
                84917,
                (rate * LIVE_MIN_GATE_MS).div_ceil(1000),
            ),
            live_fx: Effects::new(rate as f32, live),
            live_cut: CutFade::default(),
            transport_cut: CutFade::default(),
            volume,
            master: volume,
            voice_limit: if project.polyphony >= 32 { 32 } else { 16 },
            voices: 0,
            age: 0,
            id: 0,
            limiter: Limiter::new(rate as f32),
            peak: [0.0; 2],
            click_beat: -1,
            click_left: 0,
            accent: false,
            recorder: None,
            copy_audio: None,
            record_sustain: false,
            take: Clip::new(rate),
            held: [None; 128],
            record_full: false,
        };
        engine.refresh_audibility(true);
        engine
    }

    pub fn status(&self) -> Status {
        Status {
            transport: TransportStatus {
                beat: self.beat,
                bpm: self.bpm,
                playing: self.playing,
                metronome: self.metronome,
                recording: self.recorder.as_ref().map(|rec| rec.track),
                count_in: self
                    .recorder
                    .as_ref()
                    .map_or(0.0, |_| (-self.beat).max(0.0)),
                record_mode: self.recorder.as_ref().map(|rec| rec.mode),
                recording_audio_beats: self
                    .recorder
                    .as_ref()
                    .filter(|rec| rec.mode == RecordMode::Audio)
                    .map_or(0.0, |_| self.take.audio.len() as f64 * self.step),
                record_full: self.record_full,
                copying: self.copy_audio.is_some(),
            },
            live: self.live,
            tracks: std::array::from_fn(|i| self.lanes[i].status()),
            volume: self.volume,
            voices: self.voices,
            polyphony: self.voice_limit,
            peak: self.peak,
        }
    }

    pub fn notes(&self, track: usize) -> &[NoteEvent] {
        &self.lanes[track].clip.notes
    }
    pub fn recording_preview<const N: usize>(&self) -> [Option<NoteEvent>; N] {
        let Some(rec) = self
            .recorder
            .as_ref()
            .filter(|rec| rec.started && rec.mode != RecordMode::Audio)
        else {
            return [None; N];
        };
        let held = self.held.iter().flatten();
        let released_slots = N.saturating_sub(held.clone().count());
        let interval = self.take.notes.len().div_ceil(released_slots.max(1)).max(1);
        let mut held = held.map(|note| self.captured_note(*note, rec, false));
        std::array::from_fn(|index| {
            if index < released_slots {
                self.take
                    .notes
                    .get(index * interval)
                    .copied()
                    .or_else(|| held.next())
            } else {
                held.next()
            }
        })
    }
    pub fn automation(&self, track: usize) -> &[Automation] {
        &self.lanes[track].clip.automation
    }
    pub fn audio(&self, track: usize) -> &[[f32; 2]] {
        &self.lanes[track].clip.audio
    }

    fn refresh_audibility(&mut self, immediate: bool) {
        let any_solo = self.lanes.iter().any(|lane| lane.solo);
        for lane in &mut self.lanes {
            lane.audible = !lane.mute && (!any_solo || lane.solo);
            if immediate {
                lane.volume_smooth = if lane.audible { lane.volume } else { 0.0 };
            }
        }
    }
    fn synth(&mut self, track: usize) -> &mut Synth {
        if track == LIVE {
            &mut self.live_synth
        } else {
            &mut self.lanes[track].synth
        }
    }
    fn trim_voices(&mut self, prefer_live: bool) {
        loop {
            self.voices = self.live_synth.active()
                + self
                    .lanes
                    .iter()
                    .map(|lane| lane.synth.active())
                    .sum::<usize>();
            if self.voices <= self.voice_limit {
                break;
            }
            let mut candidate = self
                .live_synth
                .last_age()
                .map(|(gate, age, index)| (gate, prefer_live, age, LIVE, index));
            for (track, lane) in self.lanes.iter().enumerate() {
                if let Some((gate, age, index)) = lane.synth.last_age() {
                    let next = (gate, false, age, track, index);
                    if candidate.is_none_or(|old| next < old) {
                        candidate = Some(next);
                    }
                }
            }
            let Some((_, _, _, track, index)) = candidate else {
                break;
            };
            self.synth(track).kill_voice(index);
        }
    }
    fn note_on(&mut self, track: usize, note: u8, velocity: f32, id: u32) {
        self.age = self.age.wrapping_add(1);
        let age = self.age;
        self.synth(track).on(note, velocity, id, age);
        self.trim_voices(track == LIVE);
    }
    fn record_note(&mut self, id: u32) {
        let Some(index) = self
            .held
            .iter()
            .position(|slot| slot.is_some_and(|note| note.id == id))
        else {
            return;
        };
        let Some(note) = self.held[index].take() else {
            return;
        };
        let Some(rec) = &self.recorder else { return };
        if self.take.notes.len() == MAX_EVENTS {
            self.record_full = true;
            return;
        }
        self.take.notes.push(self.captured_note(note, rec, true));
    }
    fn captured_note(&self, note: HeldNote, rec: &Recorder, finalize: bool) -> NoteEvent {
        let length = self.lanes[rec.track].length();
        let minimum = (f64::from(self.bpm) * f64::from(LIVE_MIN_GATE_MS) / 60_000.0).max(0.005);
        let mut duration = (self.beat - note.start).clamp(minimum, length);
        let mut beat = note.start.rem_euclid(length);
        if rec.grid > 0.0 {
            beat = ((beat / rec.grid).round() * rec.grid).rem_euclid(length);
            if finalize {
                duration = ((duration / rec.grid).round() * rec.grid).clamp(rec.grid, length);
            }
        }
        NoteEvent {
            note: note.note,
            velocity: note.velocity,
            track: rec.track as u8,
            beat,
            duration,
        }
    }
    fn end_record(&mut self) {
        for index in 0..self.held.len() {
            if let Some(note) = self.held[index] {
                self.record_note(note.id);
            }
        }
        let Some(rec) = self.recorder.take() else {
            return;
        };
        if rec.return_to_live {
            self.monitor(LIVE);
        }
        if !rec.started {
            return;
        }
        let empty = if rec.mode == RecordMode::Audio {
            self.take.audio.is_empty()
        } else {
            self.take.notes.is_empty() && self.take.automation.is_empty()
        };
        if empty {
            return;
        }
        let lane = &mut self.lanes[rec.track];
        if rec.mode == RecordMode::Audio {
            std::mem::swap(&mut lane.undo.audio, &mut lane.clip.audio);
            std::mem::swap(&mut lane.undo.audio_bpm, &mut lane.clip.audio_bpm);
            std::mem::swap(&mut lane.undo.audio_rate, &mut lane.clip.audio_rate);
            std::mem::swap(&mut lane.clip.audio, &mut self.take.audio);
            lane.clip.audio_bpm = self.take.audio_bpm;
            lane.clip.audio_rate = self.take.audio_rate;
            lane.audio_undo = true;
        } else {
            lane.undo.notes.clear();
            lane.undo.automation.clear();
            if rec.mode == RecordMode::Overdub {
                // Preserve the original clip. Concatenate only up to the documented cap.
                lane.undo.notes.extend_from_slice(&lane.clip.notes);
                lane.undo
                    .automation
                    .extend_from_slice(&lane.clip.automation);
                let notes = MAX_EVENTS - lane.clip.notes.len();
                let points = MAX_AUTOMATION - lane.clip.automation.len();
                self.record_full |=
                    self.take.notes.len() > notes || self.take.automation.len() > points;
                lane.clip.notes.extend(self.take.notes.iter().take(notes));
                lane.clip
                    .automation
                    .extend(self.take.automation.iter().take(points));
            } else {
                if self.take.notes.is_empty() {
                    lane.undo.notes.extend_from_slice(&lane.clip.notes);
                } else {
                    std::mem::swap(&mut lane.undo.notes, &mut lane.clip.notes);
                    std::mem::swap(&mut lane.clip.notes, &mut self.take.notes);
                }
                std::mem::swap(&mut lane.undo.automation, &mut lane.clip.automation);
                std::mem::swap(&mut lane.clip.automation, &mut self.take.automation);
            }
            lane.clip.sort();
            lane.audio_undo = false;
        }
        lane.can_undo = true;
        lane.reset_cursor(self.beat);
    }
    fn finish_take(&mut self) {
        self.end_record();
        self.silence_live();
        self.live_cut.begin(self.rate.div_ceil(200));
    }
    pub fn finish_playback(&mut self) {
        self.playing = false;
        for lane in &mut self.lanes {
            lane.stop();
        }
    }
    pub(crate) fn finish_render(&mut self) {
        self.finish_playback();
        for lane in &mut self.lanes {
            lane.effects.thaw();
        }
    }
    fn silence_live(&mut self) {
        self.record_sustain = false;
        self.live_synth.silence();
        self.live_fx.reset();
    }

    fn stop_transport(&mut self, fade: bool) {
        self.end_record();
        self.finish_playback();
        self.beat = 0.0;
        self.click_left = 0;
        self.silence_live();
        self.live_cut = CutFade::default();
        for lane in &mut self.lanes {
            lane.synth.silence();
            lane.effects.reset();
            lane.level = 0.0;
        }
        self.voices = 0;
        if fade {
            self.transport_cut.begin(self.rate.div_ceil(200));
        } else {
            self.transport_cut = CutFade::default();
            self.peak = [0.0; 2];
        }
    }
    fn monitor(&mut self, track: usize) {
        self.monitor_track = track;
        let patch = if track == LIVE {
            self.live
        } else {
            self.lanes[track].patch
        };
        self.live_synth.patch(patch);
        self.live_fx.patch(patch);
    }
    pub fn command(&mut self, command: Command) {
        if let Some(rec) = &mut self.recorder {
            rec.started |= self.beat + EPSILON >= 0.0;
        }
        match command {
            Command::NoteOn { note, velocity, id } => {
                self.note_on(LIVE, note, velocity, id);
                if self
                    .recorder
                    .as_ref()
                    .is_some_and(|r| r.started && r.mode != RecordMode::Audio)
                {
                    if self.held.iter().all(Option::is_some) {
                        if let Some(retired) = self.held.iter().flatten().find(|note| !note.down) {
                            self.record_note(retired.id);
                        }
                    }
                    if let Some(slot) = self.held.iter_mut().find(|x| x.is_none()) {
                        *slot = Some(HeldNote {
                            id,
                            note: note.min(127),
                            velocity: finite(velocity, 0.01, 1.0, 0.8),
                            start: self.beat.max(0.0),
                            down: true,
                        });
                    } else {
                        self.record_full = true;
                    }
                }
            }
            Command::NoteOff { id } => {
                self.live_synth.off(id);
                if self.record_sustain {
                    if let Some(note) = self.held.iter_mut().flatten().find(|note| note.id == id) {
                        note.down = false;
                    }
                } else {
                    self.record_note(id);
                }
            }
            Command::Sustain { down } => {
                self.live_synth.sustain(down);
                self.record_sustain = down;
                if !down {
                    for index in 0..self.held.len() {
                        if let Some(note) = self.held[index].filter(|note| !note.down) {
                            self.record_note(note.id);
                        }
                    }
                }
            }
            Command::Bend { semitones } => self.live_synth.bend(semitones),
            Command::ReleaseInput => {
                self.record_sustain = false;
                for index in 0..self.held.len() {
                    if let Some(note) = self.held[index] {
                        self.record_note(note.id);
                    }
                }
                self.live_synth.release_all();
                self.live_synth.bend(0.0);
            }
            Command::Panic => self.stop_transport(false),
            Command::Patch { track, patch } if track == LIVE => {
                self.live = patch.sanitized();
                if self.monitor_track == LIVE {
                    self.monitor(LIVE);
                }
            }
            Command::Patch { track, patch } if track < TRACKS => {
                self.lanes[track].patch(patch);
                if self.monitor_track == track {
                    self.monitor(track);
                }
            }
            Command::Monitor { track } if track <= LIVE => self.monitor(track),
            Command::RecordParam {
                track,
                param,
                value,
            } => {
                if self.recorder.as_ref().is_some_and(|rec| {
                    rec.started && rec.track == track && rec.mode != RecordMode::Audio
                }) {
                    self.command(Command::Param {
                        track,
                        param,
                        value,
                    });
                }
            }
            Command::Param {
                track,
                param,
                value,
            } if track <= LIVE => {
                if track == self.monitor_track {
                    self.live_synth.param(param, value);
                    self.live_fx.param(param, value);
                }
                if track == LIVE {
                    self.live.set(param, value);
                } else {
                    let lane = &mut self.lanes[track];
                    if let Some(rec) = self
                        .recorder
                        .as_ref()
                        .filter(|r| r.started && r.track == track && r.mode != RecordMode::Audio)
                    {
                        if self.take.automation.len() == MAX_AUTOMATION {
                            self.record_full = true;
                        } else {
                            let mut beat = self.beat.max(0.0).rem_euclid(lane.length());
                            if rec.grid > 0.0 {
                                beat = ((beat / rec.grid).round() * rec.grid)
                                    .rem_euclid(lane.length());
                            }
                            let point = Automation {
                                beat,
                                param,
                                value: param.clamp(value),
                            };
                            if let Some(previous) = self
                                .take
                                .automation
                                .last_mut()
                                .filter(|p| p.param == param && (p.beat - beat).abs() < 0.008)
                            {
                                *previous = point;
                            } else {
                                self.take.automation.push(point);
                            }
                        }
                    } else {
                        lane.patch.set(param, value);
                    }
                    lane.param(param, value);
                }
            }
            Command::Master { volume } => self.volume = finite(volume, 0.0, 1.0, 0.75),
            Command::Polyphony { voices } => {
                self.voice_limit = if voices >= 32 { 32 } else { 16 };
                self.trim_voices(false);
            }
            Command::Bpm { bpm: value } => {
                if self
                    .recorder
                    .as_ref()
                    .is_none_or(|r| r.mode != RecordMode::Audio)
                {
                    self.bpm = bpm(value);
                    self.step = f64::from(self.bpm) / (60.0 * f64::from(self.rate));
                }
            }
            Command::TogglePlayback => self.command(Command::Play {
                enabled: !self.playing,
            }),
            Command::Play { enabled } => {
                if enabled && !self.playing {
                    self.beat = 0.0;
                    self.click_beat = -1;
                    self.playing = true;
                    for lane in &mut self.lanes {
                        lane.reset_cursor(self.beat);
                    }
                } else if !enabled {
                    self.stop_transport(true);
                }
            }
            Command::Metronome { enabled } => self.metronome = enabled,
            Command::Mix {
                track,
                volume,
                pan,
                mute,
                solo,
            } if track < TRACKS => {
                let lane = &mut self.lanes[track];
                lane.volume = finite(volume, 0.0, 1.5, 0.82);
                lane.pan = finite(pan, -1.0, 1.0, 0.0);
                lane.mute = mute;
                lane.solo = solo;
                self.refresh_audibility(false);
            }
            Command::Length { track, bars: value } if track < TRACKS && self.recorder.is_none() => {
                let lane = &mut self.lanes[track];
                lane.bars = bars(value);
                lane.stop();
                lane.reset_cursor(self.beat);
            }
            Command::Record {
                track,
                mode,
                count_in,
                grid,
            }
            | Command::RecordMonitored {
                track,
                mode,
                count_in,
                grid,
            } if track < TRACKS && self.copy_audio.is_none() => {
                if self.recorder.is_some() {
                    self.command(Command::EndRecord);
                    return;
                }
                if self.playing {
                    self.stop_transport(true);
                }
                self.command(Command::Play { enabled: true });
                let count = f64::from(count_in.min(4)) * 4.0;
                self.beat = -count;
                self.click_beat = -(count as i64) - 1;
                self.take.clear();
                self.take.audio_bpm = self.bpm;
                self.held.fill(None);
                self.record_full = false;
                let return_to_live = matches!(command, Command::RecordMonitored { .. });
                if return_to_live && mode != RecordMode::Audio {
                    self.monitor(track);
                }
                self.recorder = Some(Recorder {
                    track,
                    mode,
                    grid: if [0.25, 0.5, 1.0].contains(&grid) {
                        grid
                    } else {
                        0.0
                    },
                    started: count == 0.0,
                    return_to_live,
                });
            }
            Command::EndRecord => {
                if self.recorder.as_ref().is_some_and(|rec| !rec.started) {
                    self.stop_transport(true);
                } else if self.recorder.is_some() {
                    self.finish_take();
                }
            }
            Command::Undo { track }
                if track < TRACKS && self.recorder.is_none() && self.copy_audio.is_none() =>
            {
                let lane = &mut self.lanes[track];
                if lane.can_undo {
                    if lane.audio_undo {
                        std::mem::swap(&mut lane.clip.audio, &mut lane.undo.audio);
                        std::mem::swap(&mut lane.clip.audio_bpm, &mut lane.undo.audio_bpm);
                        std::mem::swap(&mut lane.clip.audio_rate, &mut lane.undo.audio_rate);
                    } else {
                        std::mem::swap(&mut lane.clip.notes, &mut lane.undo.notes);
                        std::mem::swap(&mut lane.clip.automation, &mut lane.undo.automation);
                    }
                    lane.can_undo = false;
                    lane.stop();
                    lane.patch(lane.patch);
                    lane.reset_cursor(self.beat);
                }
            }
            Command::Clear { track }
                if track < TRACKS && self.recorder.is_none() && self.copy_audio.is_none() =>
            {
                let lane = &mut self.lanes[track];
                lane.clip.clear();
                lane.can_undo = false;
                lane.stop();
                lane.patch(lane.patch);
                lane.reset_cursor(self.beat);
            }
            Command::Duplicate { from, to }
                if from < TRACKS
                    && to < TRACKS
                    && from != to
                    && self.recorder.is_none()
                    && self.copy_audio.is_none() =>
            {
                let [source, target] = self
                    .lanes
                    .get_disjoint_mut([from, to])
                    .expect("validated tracks");
                target.clip.notes.clear();
                target.clip.automation.clear();
                target.clip.notes.extend_from_slice(&source.clip.notes);
                target
                    .clip
                    .automation
                    .extend_from_slice(&source.clip.automation);
                if source.clip.audio.is_empty() {
                    target.clip.audio.clear();
                } else {
                    self.take.audio.clear();
                    self.copy_audio = Some((from, to));
                }
                for note in &mut target.clip.notes {
                    note.track = to as u8;
                }
                target.bars = source.bars;
                target.patch(source.patch);
                target.volume = source.volume;
                target.pan = source.pan;
                target.stop();
                target.can_undo = false;
                target.reset_cursor(self.beat);
                if self.monitor_track == to {
                    self.monitor(to);
                }
            }
            _ => {}
        }
    }

    fn sequence_lane(&mut self, track: usize) {
        let beat = self.beat;
        let lane = &mut self.lanes[track];
        if lane.next_off <= beat + EPSILON {
            lane.next_off = f64::INFINITY;
            for slot in &mut lane.pending {
                if let Some(note) = *slot {
                    if note.end <= beat + EPSILON {
                        lane.synth.off(note.id);
                        *slot = None;
                    } else {
                        lane.next_off = lane.next_off.min(note.end);
                    }
                }
            }
        }
        let length = lane.length();
        let cycle = ((beat + EPSILON) / length).floor() as i64;
        if lane.cycle != cycle {
            lane.cycle = cycle;
            lane.note_index = 0;
            lane.auto_index = 0;
        }
        let cycle_start = cycle as f64 * length;
        let local = (beat - cycle_start).max(0.0);
        while let Some(point) = lane
            .clip
            .automation
            .get(lane.auto_index)
            .copied()
            .filter(|point| point.beat <= local + EPSILON)
        {
            lane.param(point.param, point.value);
            lane.auto_index += 1;
        }
        let mut added = false;
        while let Some(event) = lane
            .clip
            .notes
            .get(lane.note_index)
            .copied()
            .filter(|event| event.beat < length && event.beat <= local + EPSILON)
        {
            lane.note_index += 1;
            if let Some(slot) = lane.pending.iter_mut().find(|slot| slot.is_none()) {
                self.id = self.id.wrapping_add(1);
                self.age = self.age.wrapping_add(1);
                lane.synth.on(event.note, event.velocity, self.id, self.age);
                let end = cycle_start + event.beat + event.duration;
                lane.next_off = lane.next_off.min(end);
                *slot = Some(Playback { id: self.id, end });
                added = true;
            }
        }
        // Revisit the cursor only for a note, automation point, or loop boundary.
        lane.next_event = lane.next_off;
        if !lane.clip.notes.is_empty() || !lane.clip.automation.is_empty() {
            lane.next_event = lane.next_event.min(cycle_start + length);
            if let Some(note) = lane.clip.notes.get(lane.note_index) {
                lane.next_event = lane.next_event.min(cycle_start + note.beat);
            }
            if let Some(point) = lane.clip.automation.get(lane.auto_index) {
                lane.next_event = lane.next_event.min(cycle_start + point.beat);
            }
        }
        if added {
            self.trim_voices(true);
        }
    }

    pub fn sample(&mut self, input: [f32; 2]) -> [f32; 2] {
        if self.playing {
            if let Some(rec) = &mut self.recorder {
                rec.started |= self.beat + EPSILON >= 0.0;
                if rec.started && rec.mode != RecordMode::Overdub {
                    let length = self.lanes[rec.track].length();
                    if self.beat + EPSILON >= length
                        || (rec.mode == RecordMode::Audio
                            && self.take.audio.len() == AUDIO_CAPACITY)
                    {
                        self.record_full |= rec.mode == RecordMode::Audio
                            && self.take.audio.len() == AUDIO_CAPACITY;
                        self.finish_take();
                    }
                }
            }
            if self.beat + EPSILON >= 0.0 {
                for track in 0..TRACKS {
                    if self.lanes[track].next_event <= self.beat + EPSILON {
                        self.sequence_lane(track);
                    }
                }
            }
        }

        let fade_frames = self.rate.div_ceil(200);
        let live = self.live_synth.sample(self.bpm);
        let mut mix = self.live_fx.sample(live, self.bpm);
        if self
            .recorder
            .as_ref()
            .is_some_and(|r| r.mode == RecordMode::Audio)
        {
            let to_record = std::array::from_fn(|i| (mix[i] + input[i] * 0.7).clamp(-1.0, 1.0));
            for (sample, mic) in mix.iter_mut().zip(input) {
                *sample += mic * 0.7;
            }
            if self.recorder.as_ref().is_some_and(|r| r.started)
                && self.take.audio.len() < AUDIO_CAPACITY
            {
                self.take.audio.push(to_record);
            }
        }
        mix = self.live_cut.sample(mix, fade_frames);
        for lane in &mut self.lanes {
            let layer = lane.sample(self.beat, self.playing && self.beat >= 0.0, self.bpm);
            for (sample, channel) in mix.iter_mut().zip(layer) {
                *sample += channel;
            }
        }
        if self.playing {
            let integer = (self.beat + EPSILON).floor() as i64;
            let count_in = self.recorder.as_ref().is_some_and(|r| !r.started);
            if integer != self.click_beat {
                self.click_beat = integer;
                self.accent = integer % 4 == 0;
                if self.metronome || count_in {
                    self.click_left = self.rate * 28 / 1000;
                }
            }
            if self.click_left > 0 {
                let duration = self.rate * 28 / 1000;
                let t = (duration - self.click_left) as f32 / self.rate as f32;
                let pitch = if self.accent { 1590.0 } else { 1080.0 };
                let wave = (t * TAU * pitch).sin() * (1.0 - t / 0.028).max(0.0).powi(3) * 0.13;
                for sample in &mut mix {
                    *sample += wave;
                }
                self.click_left -= 1;
            }
            self.beat += self.step;
        } else {
            self.click_left = 0;
        }
        self.master += 0.0025 * (self.volume - self.master);
        let output = self.limiter.sample(mix.map(|value| {
            if value.is_finite() {
                value * self.master
            } else {
                0.0
            }
        }));
        let output = self.transport_cut.sample(output, fade_frames);
        for (peak, value) in self.peak.iter_mut().zip(output) {
            *peak = (*peak * 0.9998).max(value.abs());
        }
        output
    }
    pub fn block_ended(&mut self) {
        if let Some((from, to)) = self.copy_audio {
            let [source, target] = self
                .lanes
                .get_disjoint_mut([from, to])
                .expect("validated tracks");
            let offset = self.take.audio.len();
            let end = (offset + 8192).min(source.clip.audio.len());
            self.take
                .audio
                .extend_from_slice(&source.clip.audio[offset..end]);
            if end == source.clip.audio.len() {
                std::mem::swap(&mut target.clip.audio, &mut self.take.audio);
                target.clip.audio_bpm = source.clip.audio_bpm;
                target.clip.audio_rate = source.clip.audio_rate;
                self.copy_audio = None;
            }
        }
        self.voices = self.live_synth.active()
            + self
                .lanes
                .iter()
                .map(|lane| lane.synth.active())
                .sum::<usize>();
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices
    }
}
