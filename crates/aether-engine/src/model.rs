use serde::{Deserialize, Serialize};

pub const TRACKS: usize = 8;
pub const LIVE: usize = TRACKS;
pub const MAX_EVENTS: usize = 2048;
pub const MAX_AUTOMATION: usize = 2048;
pub const MAX_AUDIO_SECONDS: usize = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wave {
    #[default]
    Sine,
    Triangle,
    Square,
    Saw,
    White,
    Pink,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Filter {
    #[default]
    Low,
    High,
    Band,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Glide {
    #[default]
    Off,
    Legato,
    Always,
}

macro_rules! params {
    ($($name:ident: $min:literal, $max:literal, $default:literal);+ $(;)?) => {
        #[repr(usize)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum Param { $($name),+ }
        impl Param {
            pub const ALL: &'static [Self] = &[$(Self::$name),+];
            pub fn clamp(self, value: f32) -> f32 {
                let (min, max, default) = match self { $(Self::$name => ($min, $max, $default)),+ };
                if value.is_finite() { value.clamp(min, max) } else { default }
            }
        }
        pub const PARAM_COUNT: usize = Param::ALL.len();
        const DEFAULTS: [f32; PARAM_COUNT] = [$($default),+];
    };
}
params! {
    OscMix: 0.0, 1.0, 0.28; Detune: 0.0, 50.0, 6.0; Sub: 0.0, 1.0, 0.08;
    Spread: 0.0, 1.0, 0.55; Attack: 0.002, 12.0, 0.26; Decay: 0.003, 12.0, 1.2;
    Sustain: 0.0, 1.0, 0.72; Release: 0.004, 18.0, 1.8; Cutoff: 25.0, 18000.0, 2700.0;
    Resonance: 0.0, 0.95, 0.22; LfoRate: 0.018, 16.0, 0.16; LfoPitch: 0.0, 2.0, 0.014;
    LfoAmp: 0.0, 1.0, 0.06; LfoFilter: 0.0, 5.0, 0.65; LfoPan: 0.0, 1.0, 0.24;
    Fm: 0.0, 5.0, 0.0; FmRatio: 0.25, 8.0, 2.0; GlideTime: 0.0, 5.0, 0.25;
    Drift: 0.0, 0.75, 0.032; PitchEnv: -24.0, 24.0, 0.0; PitchDecay: 0.01, 6.0, 0.32;
    Reverb: 0.0, 1.0, 0.34; Size: 0.0, 1.0, 0.72; Shimmer: 0.0, 0.7, 0.0;
    Delay: 0.0, 1.0, 0.15; DelayBeats: 0.125, 2.0, 0.75; Feedback: 0.0, 0.86, 0.37;
    Chorus: 0.0, 1.0, 0.14; Phaser: 0.0, 1.0, 0.0; Drive: 0.0, 1.0, 0.04;
    Tremolo: 0.0, 1.0, 0.0; Width: 0.0, 1.7, 1.12; OutCutoff: 40.0, 20000.0, 12500.0;
    FxMix: 0.0, 1.0, 0.78; Arp: 0.0, 1.0, 0.0; ArpBeats: 0.125, 2.0, 0.5;
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Patch {
    pub wave_a: Wave,
    pub wave_b: Wave,
    pub filter: Filter,
    pub glide: Glide,
    pub linear: bool,
    pub mono: bool,
    pub unison: u8,
    pub ping_pong: bool,
    pub freeze: bool,
    pub bypass: bool,
    #[serde(with = "values_serde")]
    pub values: [f32; PARAM_COUNT],
}
impl Default for Patch {
    fn default() -> Self {
        Self {
            wave_a: Wave::Triangle,
            wave_b: Wave::Saw,
            filter: Filter::Low,
            glide: Glide::Off,
            linear: false,
            mono: false,
            unison: 2,
            ping_pong: true,
            freeze: false,
            bypass: false,
            values: DEFAULTS,
        }
    }
}
impl Patch {
    pub fn get(&self, param: Param) -> f32 {
        self.values[param as usize]
    }
    pub fn set(&mut self, param: Param, value: f32) {
        self.values[param as usize] = param.clamp(value);
    }
    pub fn sanitized(mut self) -> Self {
        for &param in Param::ALL {
            self.set(param, self.get(param));
        }
        self.unison = self.unison.clamp(1, 4);
        self
    }
}

mod values_serde {
    use super::{DEFAULTS, PARAM_COUNT};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(
        values: &[f32; PARAM_COUNT],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        values.as_slice().serialize(serializer)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<[f32; PARAM_COUNT], D::Error> {
        let input = Vec::<f32>::deserialize(deserializer)?;
        let mut values = DEFAULTS;
        for (target, value) in values.iter_mut().zip(input) {
            *target = value;
        }
        Ok(values)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct NoteEvent {
    pub note: u8,
    pub beat: f64,
    pub duration: f64,
    pub velocity: f32,
    pub track: u8,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Automation {
    pub beat: f64,
    pub param: Param,
    pub value: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioClip {
    pub bpm: f32,
    pub sample_rate: u32,
    pub frames: Vec<[f32; 2]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub name: String,
    pub preset: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset_base: Option<Patch>,
    pub patch: Patch,
    pub bars: u8,
    pub mute: bool,
    pub solo: bool,
    pub volume: f32,
    pub pan: f32,
    pub notes: Vec<NoteEvent>,
    pub automation: Vec<Automation>,
    pub audio: Option<AudioClip>,
}
impl Default for Track {
    fn default() -> Self {
        Self {
            name: String::new(),
            preset: String::from("Celestial Drift"),
            preset_base: None,
            patch: Patch::default(),
            bars: 4,
            mute: false,
            solo: false,
            volume: 0.82,
            pan: 0.0,
            notes: Vec::new(),
            automation: Vec::new(),
            audio: None,
        }
    }
}
impl Track {
    pub fn length(&self) -> f64 {
        bars(self.bars) as f64 * 4.0
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub version: u32,
    pub bpm: f32,
    pub volume: f32,
    pub polyphony: usize,
    pub metronome: bool,
    pub live: Patch,
    pub live_preset: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live_preset_base: Option<Patch>,
    pub tracks: [Track; TRACKS],
}
impl Default for Project {
    fn default() -> Self {
        Self {
            version: 1,
            bpm: 80.0,
            volume: 0.75,
            polyphony: 16,
            metronome: false,
            live: Patch::default(),
            live_preset: "Celestial Drift".into(),
            live_preset_base: None,
            tracks: std::array::from_fn(|i| Track {
                name: format!("Capa {}", i + 1),
                ..Track::default()
            }),
        }
    }
}

pub fn finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}
pub fn bars(value: u8) -> u8 {
    match value {
        1 | 2 | 4 | 8 | 16 => value,
        _ => 4,
    }
}
pub fn bpm(value: f32) -> f32 {
    finite(value, 35.0, 250.0, 80.0)
}
pub fn note_hz(note: u8) -> f32 {
    440.0 * ((f32::from(note) - 69.0) / 12.0).exp2()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordMode {
    Notes,
    Overdub,
    Audio,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Command {
    NoteOn {
        note: u8,
        velocity: f32,
        id: u32,
    },
    NoteOff {
        id: u32,
    },
    Sustain {
        down: bool,
    },
    Bend {
        semitones: f32,
    },
    Panic,
    ReleaseInput,
    Monitor {
        track: usize,
    },
    Patch {
        track: usize,
        patch: Patch,
    },
    Param {
        track: usize,
        param: Param,
        value: f32,
    },
    RecordParam {
        track: usize,
        param: Param,
        value: f32,
    },
    Master {
        volume: f32,
    },
    Polyphony {
        voices: usize,
    },
    Bpm {
        bpm: f32,
    },
    Play {
        enabled: bool,
    },
    TogglePlayback,
    Metronome {
        enabled: bool,
    },
    Mix {
        track: usize,
        volume: f32,
        pan: f32,
        mute: bool,
        solo: bool,
    },
    Length {
        track: usize,
        bars: u8,
    },
    Record {
        track: usize,
        mode: RecordMode,
        count_in: u8,
        grid: f64,
    },
    RecordMonitored {
        track: usize,
        mode: RecordMode,
        count_in: u8,
        grid: f64,
    },
    EndRecord,
    Undo {
        track: usize,
    },
    Clear {
        track: usize,
    },
    Duplicate {
        from: usize,
        to: usize,
    },
}
