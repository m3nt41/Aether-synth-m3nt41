use crate::effects::{Effects, Limiter};
use crate::model::{Command, Patch, LIVE};
use crate::presets::factory;
use crate::synth::Synth;
use std::cell::RefCell;

const MAX_FRAMES: usize = 512;
const VOICES: usize = 16;
const BPM: f32 = 80.0;

struct Instrument {
    synth: Synth,
    effects: Effects,
    limiter: Limiter,
    age: u64,
}

impl Instrument {
    fn new(rate: u32) -> Self {
        let patch = factory()[0].patch;
        Self {
            synth: Synth::new(rate as f32, patch, 91, rate.div_ceil(50)),
            effects: Effects::new(rate as f32, patch),
            limiter: Limiter::new(rate as f32),
            age: 0,
        }
    }

    fn command(&mut self, command: Command) {
        match command {
            Command::NoteOn { note, velocity, id } => {
                self.age += 1;
                self.synth.on(note.min(127), velocity, id, self.age);
                if self.synth.active() > VOICES {
                    if let Some((_, _, index)) = self.synth.last_age() {
                        self.synth.kill_voice(index);
                    }
                }
            }
            Command::NoteOff { id } => self.synth.off(id),
            Command::Sustain { down } => self.synth.sustain(down),
            Command::Bend { semitones } => self.synth.bend(semitones),
            Command::ReleaseInput => {
                self.synth.release_all();
                self.synth.bend(0.0);
            }
            Command::Panic => {
                self.synth.silence();
                self.effects.reset();
            }
            Command::Patch { track: LIVE, patch } => self.patch(patch.sanitized()),
            Command::Param {
                track: LIVE,
                param,
                value,
            } => {
                self.synth.param(param, value);
                self.effects.param(param, value);
            }
            _ => {}
        }
    }

    fn patch(&mut self, patch: Patch) {
        self.synth.patch(patch);
        self.effects.patch(patch);
    }

    fn sample(&mut self) -> [f32; 2] {
        self.limiter
            .sample(self.effects.sample(self.synth.sample(BPM), BPM))
    }
}

struct WebState {
    instrument: Option<Instrument>,
    // Commands and the initial preset library are exchanged outside rendering.
    json: [u8; 16 * 1024],
    stereo: [[f32; 2]; MAX_FRAMES],
}

thread_local! {
    static WEB: RefCell<WebState> = const { RefCell::new(WebState {
        instrument: None, json: [0; 16 * 1024], stereo: [[0.0; 2]; MAX_FRAMES],
    }) };
}

#[no_mangle]
extern "C" fn aether_json() -> *mut u8 {
    WEB.with_borrow_mut(|state| state.json.as_mut_ptr())
}

#[no_mangle]
extern "C" fn aether_presets() -> usize {
    WEB.with_borrow_mut(|state| {
        let mut writer = &mut state.json[..];
        if serde_json::to_writer(&mut writer, &factory()).is_err() {
            return 0;
        }
        let remaining = writer.len();
        state.json.len() - remaining
    })
}

#[no_mangle]
extern "C" fn aether_start(rate: u32) {
    WEB.with_borrow_mut(|state| {
        state.instrument = Some(Instrument::new(rate.clamp(8_000, 192_000)));
    });
}

#[no_mangle]
extern "C" fn aether_command(length: usize) {
    WEB.with_borrow_mut(|state| {
        if let (Some(instrument), Some(json)) = (&mut state.instrument, state.json.get(..length)) {
            if let Ok(command) = serde_json::from_slice(json) {
                instrument.command(command);
            }
        }
    });
}

#[no_mangle]
extern "C" fn aether_render(frames: usize) -> *const [f32; 2] {
    WEB.with_borrow_mut(|state| {
        if let Some(instrument) = &mut state.instrument {
            for frame in state.stereo.iter_mut().take(frames) {
                *frame = instrument.sample();
            }
        }
        state.stereo.as_ptr()
    })
}
