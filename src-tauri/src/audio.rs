use aether_engine::model::{AudioClip, Command, NoteEvent, Project, RecordMode, TRACKS};
use aether_engine::{Engine, Status};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, SampleFormat, SampleRate, SizedSample, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const SCOPE: usize = 512;
const SNAPSHOT_CHUNK: usize = 8192;
const MAX_AUDIO_FRAMES: usize = 24 * 48_000;
const REQUEST_ITEMS: usize = 1024;
type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Default, Deserialize)]
pub struct Settings {
    pub rate: Option<u32>,
    pub buffer: Option<u32>,
    pub device: Option<String>,
    pub input: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeviceInfo {
    pub name: String,
    pub backend: String,
    pub sample_rate: u32,
    pub input: bool,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Default, Serialize)]
pub struct Metrics {
    cpu: f32,
    worst_ms: f32,
    late_blocks: u32,
    processing_overruns: u32,
    delivery_gaps: u32,
    callbacks: u32,
    stream_errors: u32,
    latency_ms: f32,
    frames: usize,
}

#[derive(Clone, Serialize)]
pub struct Telemetry {
    pub status: Status,
    pub wave: Vec<f32>,
    pub device: DeviceInfo,
    pub timeline: [Vec<NoteEvent>; TRACKS],
    pub recording_preview: Vec<NoteEvent>,
    pub metrics: Metrics,
}

#[allow(clippy::large_enum_variant)]
enum Input {
    Event(Command),
    Record {
        track: usize,
        mode: RecordMode,
        count_in: u8,
        grid: f64,
    },
    Snapshot(Box<Project>),
    Load(Box<Engine>),
}

enum Reply {
    Recording { copied_instrument: bool },
    Snapshot(Box<Project>),
    Loaded(Box<Engine>),
    Busy(Box<Project>),
}

struct Probe {
    status: Status,
    wave: [f32; SCOPE],
    timeline: [[Option<NoteEvent>; 48]; TRACKS],
    recording_preview: [Option<NoteEvent>; 48],
    metrics: Metrics,
}

struct Work {
    command: Consumer<Input>,
    midi: Consumer<Command>,
    reply: Producer<Reply>,
    monitor: Producer<Probe>,
    mic: Consumer<[f32; 2]>,
    errors: Arc<AtomicU32>,
    engine: Box<Engine>,
    ready: Option<Reply>,
    snapshot: Option<(Box<Project>, usize, usize)>,
    rate: u32,
    wave: [f32; SCOPE],
    wave_head: usize,
    elapsed: usize,
    timing: Metrics,
    previous: Option<(Instant, f32)>,
    mic_enabled: bool,
}
impl Work {
    fn input(&mut self) {
        if let Some(reply) = self.ready.take() {
            if let Err(rtrb::PushError::Full(reply)) = self.reply.push(reply) {
                self.ready = Some(reply);
            }
        }
        for _ in 0..64 {
            if self.snapshot.is_some() || self.ready.is_some() {
                break;
            }
            let Ok(command) = self.command.pop() else {
                break;
            };
            match command {
                Input::Event(event) => self.engine.command(event),
                Input::Record {
                    track,
                    mode,
                    count_in,
                    grid,
                } => {
                    let status = self.engine.status();
                    let lane = status.tracks[track];
                    let mut copied_instrument = false;
                    if status.transport.recording.is_none() && !status.transport.copying {
                        self.engine.command(Command::RecordMonitored {
                            track,
                            mode,
                            count_in,
                            grid,
                        });
                        if mode != RecordMode::Audio
                            && lane.notes == 0
                            && lane.automation == 0
                            && lane.audio_frames == 0
                        {
                            self.engine.command(Command::Patch {
                                track,
                                patch: status.live,
                            });
                            copied_instrument = true;
                        }
                    }
                    self.ready = Some(Reply::Recording { copied_instrument });
                }
                Input::Load(mut engine) => {
                    std::mem::swap(&mut self.engine, &mut engine);
                    self.ready = Some(Reply::Loaded(engine));
                }
                Input::Snapshot(mut project) => {
                    let status = self.engine.status();
                    if status.transport.recording.is_some() || status.transport.copying {
                        self.ready = Some(Reply::Busy(project));
                        break;
                    }
                    project.live = status.live;
                    project.bpm = status.transport.bpm;
                    project.volume = status.volume;
                    project.polyphony = status.polyphony;
                    project.metronome = status.transport.metronome;
                    for (index, (track, state)) in
                        project.tracks.iter_mut().zip(status.tracks).enumerate()
                    {
                        track.patch = state.patch;
                        track.bars = state.bars;
                        track.mute = state.mute;
                        track.solo = state.solo;
                        track.volume = state.volume;
                        track.pan = state.pan;
                        track.notes.extend_from_slice(self.engine.notes(index));
                        track
                            .automation
                            .extend_from_slice(self.engine.automation(index));
                        if let Some(audio) = &mut track.audio {
                            audio.bpm = state.audio_bpm;
                            audio.sample_rate = state.audio_rate;
                        }
                    }
                    self.snapshot = Some((project, 0, 0));
                }
            }
        }
        if let Some((mut project, mut track, offset)) = self.snapshot.take() {
            while track < TRACKS && self.engine.audio(track).is_empty() {
                track += 1;
            }
            if track == TRACKS {
                self.ready = Some(Reply::Snapshot(project));
            } else {
                let end = (offset + SNAPSHOT_CHUNK).min(self.engine.audio(track).len());
                let audio = project.tracks[track]
                    .audio
                    .as_mut()
                    .expect("buffer prepared on worker");
                audio
                    .frames
                    .extend_from_slice(&self.engine.audio(track)[offset..end]);
                let position = if end == self.engine.audio(track).len() {
                    (track + 1, 0)
                } else {
                    (track, end)
                };
                self.snapshot = Some((project, position.0, position.1));
            }
        }
        for _ in 0..64 {
            let Ok(command) = self.midi.pop() else { break };
            self.engine.command(command);
        }
    }

    fn callback<T>(&mut self, output: &mut [T], channels: usize, hardware_latency: Option<f64>)
    where
        T: SizedSample + cpal::FromSample<f32>,
    {
        let start = Instant::now();
        let frames = output.len() / channels;
        let budget = frames as f32 / self.rate as f32;
        let delivery_gap =
            self.previous
                .replace((start, budget))
                .is_some_and(|(previous, period)| {
                    start.duration_since(previous).as_secs_f32() > period * 2.0 + 0.004
                });
        self.input();
        if self.mic_enabled {
            // Bound the input age even if the capture endpoint runs slightly faster.
            for _ in 0..frames.min(2048) {
                if self.mic.slots() <= frames.saturating_mul(3).max(512) {
                    break;
                }
                let _ = self.mic.pop();
            }
        }
        for frame in output.chunks_exact_mut(channels) {
            let input = if self.mic_enabled {
                self.mic.pop().unwrap_or([0.0; 2])
            } else {
                [0.0; 2]
            };
            let [left, right] = self.engine.sample(input);
            self.wave[self.wave_head] = (left + right) * 0.5;
            self.wave_head = (self.wave_head + 1) % SCOPE;
            if channels == 1 {
                frame[0] = T::from_sample((left + right) * 0.5);
            } else {
                frame[0] = T::from_sample(left);
                frame[1] = T::from_sample(right);
                frame[2..].fill(T::from_sample(0.0));
            }
        }
        self.elapsed += frames;
        self.engine.block_ended();
        let probe =
            (self.elapsed >= self.rate as usize / 24 && self.monitor.slots() > 0).then(|| {
                self.elapsed = 0;
                let wave = std::array::from_fn(|i| self.wave[(self.wave_head + i) % SCOPE]);
                let timeline = std::array::from_fn(|track| {
                    let notes = self.engine.notes(track);
                    let interval = notes.len().div_ceil(48).max(1);
                    std::array::from_fn(|i| notes.get(i * interval).copied())
                });
                (
                    self.engine.status(),
                    wave,
                    timeline,
                    self.engine.recording_preview(),
                )
            });
        let seconds = start.elapsed().as_secs_f32();
        let overrun = seconds > budget && frames > 0;
        self.timing.callbacks = self.timing.callbacks.saturating_add(1);
        self.timing.worst_ms = self.timing.worst_ms.max(seconds * 1000.0);
        self.timing.processing_overruns = self
            .timing
            .processing_overruns
            .saturating_add(u32::from(overrun));
        self.timing.delivery_gaps = self
            .timing
            .delivery_gaps
            .saturating_add(u32::from(delivery_gap));
        self.timing.late_blocks = self
            .timing
            .late_blocks
            .saturating_add(u32::from(overrun || delivery_gap));
        if budget > 0.0 {
            self.timing.cpu += 0.07 * (seconds * 100.0 / budget - self.timing.cpu);
        }
        if let Some((status, wave, timeline, recording_preview)) = probe {
            let _ = self.monitor.push(Probe {
                status,
                wave,
                timeline,
                recording_preview,
                metrics: Metrics {
                    stream_errors: self.errors.load(Relaxed),
                    latency_ms: (hardware_latency.unwrap_or(f64::from(budget)) * 1000.0) as f32,
                    frames,
                    ..self.timing
                },
            });
        }
    }
}

pub struct Audio {
    command: Mutex<Producer<Input>>,
    midi: Mutex<Option<Producer<Command>>>,
    reply: Mutex<Consumer<Reply>>,
    monitor: Mutex<Consumer<Probe>>,
    last: Mutex<Telemetry>,
    _stop: mpsc::Sender<()>,
}
impl Audio {
    pub fn start(settings: Settings, project: Project) -> Result<Self> {
        Self::start_internal(settings, project, None)
    }

    pub fn offline(project: Project, error: String) -> Result<Self> {
        Self::start_internal(Settings::default(), project, Some(error))
    }

    fn start_internal(
        settings: Settings,
        project: Project,
        fallback: Option<String>,
    ) -> Result<Self> {
        let (tx, rx) = RingBuffer::new(REQUEST_ITEMS);
        let (midi_tx, midi_rx) = RingBuffer::new(256);
        let (reply_tx, reply_rx) = RingBuffer::new(2);
        let (monitor_tx, monitor_rx) = RingBuffer::new(4);
        let (mic_tx, mic_rx) = RingBuffer::new(16384);
        let (stop, stopped) = mpsc::channel();
        let (ready, running) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("aether-wasapi".into())
            .spawn(move || {
                let device = match fallback {
                    Some(error) => Err(error),
                    None => select(&settings),
                };
                let rate = device
                    .as_ref()
                    .map_or(48_000, |(_, config, _, _)| config.sample_rate.0);
                let engine = Box::new(Engine::new(rate, &project));
                let initial = engine.status();
                let errors = Arc::new(AtomicU32::new(0));
                let make_work = |engine: Box<Engine>, mic_enabled| Work {
                    command: rx,
                    midi: midi_rx,
                    reply: reply_tx,
                    monitor: monitor_tx,
                    mic: mic_rx,
                    errors: Arc::clone(&errors),
                    engine,
                    ready: None,
                    snapshot: None,
                    rate,
                    wave: [0.0; SCOPE],
                    wave_head: 0,
                    elapsed: rate as usize / 24,
                    timing: Metrics::default(),
                    previous: None,
                    mic_enabled,
                };
                let initial_metrics = Metrics::default();
                match device {
                    Ok((device, config, format, mut info)) => {
                        let capture = if settings.input {
                            capture(rate, mic_tx, Arc::clone(&errors))
                        } else {
                            Ok(None)
                        };
                        let input = match capture {
                            Ok(input) => input,
                            Err(error) => {
                                info.error = Some(error);
                                None
                            }
                        };
                        info.input = input.is_some();
                        let work = make_work(engine, info.input);
                        match output(device, &config, format, work, Arc::clone(&errors)) {
                            Ok(stream) => {
                                let result =
                                    stream.play().map_err(|error| format!("WASAPI: {error}"));
                                if result.is_ok() {
                                    let _ = ready.send(Ok(Telemetry {
                                        status: initial,
                                        wave: vec![0.0; SCOPE],
                                        device: info,
                                        timeline: std::array::from_fn(|_| Vec::new()),
                                        recording_preview: Vec::new(),
                                        metrics: initial_metrics,
                                    }));
                                    let _ = stopped.recv();
                                } else {
                                    let _ = ready.send(result.map(|_| unreachable!()));
                                }
                            }
                            Err(error) => {
                                let _ = ready.send(Err(error));
                            }
                        }
                    }
                    Err(error) => {
                        let info = DeviceInfo {
                            name: "Salida no disponible".into(),
                            backend: "WASAPI".into(),
                            sample_rate: rate,
                            input: false,
                            error: Some(error),
                        };
                        let mut work = make_work(engine, false);
                        let _ = ready.send(Ok(Telemetry {
                            status: initial,
                            wave: vec![0.0; SCOPE],
                            device: info,
                            timeline: std::array::from_fn(|_| Vec::new()),
                            recording_preview: Vec::new(),
                            metrics: initial_metrics,
                        }));
                        while matches!(
                            stopped.recv_timeout(Duration::from_millis(16)),
                            Err(mpsc::RecvTimeoutError::Timeout)
                        ) {
                            // Permit editing and offline export without advancing a transport on a fake device.
                            work.input();
                            work.engine.block_ended();
                            if work.monitor.slots() > 0 {
                                let _ = work.monitor.push(Probe {
                                    status: work.engine.status(),
                                    wave: [0.0; SCOPE],
                                    timeline: [[None; 48]; TRACKS],
                                    recording_preview: [None; 48],
                                    metrics: initial_metrics,
                                });
                            }
                        }
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        let initial = running
            .recv_timeout(Duration::from_secs(8))
            .map_err(|error| error.to_string())??;
        Ok(Self {
            command: Mutex::new(tx),
            midi: Mutex::new(Some(midi_tx)),
            reply: Mutex::new(reply_rx),
            monitor: Mutex::new(monitor_rx),
            last: Mutex::new(initial),
            _stop: stop,
        })
    }

    pub fn send(&self, event: Command) -> Result<()> {
        self.request(Input::Event(event))
    }

    pub fn record(&self, track: usize, mode: RecordMode, count_in: u8, grid: f64) -> Result<bool> {
        self.request(Input::Record {
            track,
            mode,
            count_in,
            grid,
        })?;
        match self.reply()? {
            Reply::Recording { copied_instrument } => Ok(copied_instrument),
            _ => Err("Respuesta de dispositivo inesperada".into()),
        }
    }

    fn request(&self, event: Input) -> Result<()> {
        self.command
            .lock()
            .map_err(|error| error.to_string())?
            .push(event)
            .map_err(|_| "Cola de audio llena".into())
    }

    fn reply(&self) -> Result<Reply> {
        let mut reader = self.reply.lock().map_err(|error| error.to_string())?;
        let deadline = Instant::now() + Duration::from_secs(45);
        loop {
            if let Ok(reply) = reader.pop() {
                return Ok(reply);
            }
            if Instant::now() >= deadline {
                return Err("El dispositivo dejó de responder".into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    pub fn snapshot(&self, names: &Project) -> Result<Project> {
        let mut project = Box::new(Project::default());
        project.live_preset.clone_from(&names.live_preset);
        project.live_preset_base = names.live_preset_base;
        for (track, old) in project.tracks.iter_mut().zip(&names.tracks) {
            track.name.clone_from(&old.name);
            track.preset.clone_from(&old.preset);
            track.preset_base = old.preset_base;
            track.notes.reserve(aether_engine::model::MAX_EVENTS);
            track
                .automation
                .reserve(aether_engine::model::MAX_AUTOMATION);
            track.audio = Some(AudioClip {
                bpm: 80.0,
                sample_rate: 48_000,
                frames: Vec::with_capacity(MAX_AUDIO_FRAMES),
            });
        }
        self.request(Input::Snapshot(project))?;
        match self.reply()? {
            Reply::Snapshot(mut project) => {
                for track in &mut project.tracks {
                    if track
                        .audio
                        .as_ref()
                        .is_some_and(|audio| audio.frames.is_empty())
                    {
                        track.audio = None;
                    }
                }
                Ok(*project)
            }
            Reply::Busy(_scratch) => {
                Err("Finaliza la grabación o espera a que termine la duplicación".into())
            }
            _ => Err("Respuesta de dispositivo inesperada".into()),
        }
    }

    pub fn load(&self, project: &Project) -> Result<()> {
        let rate = self
            .last
            .lock()
            .map_err(|error| error.to_string())?
            .device
            .sample_rate;
        self.request(Input::Load(Box::new(Engine::new(rate, project))))?;
        match self.reply()? {
            Reply::Loaded(_old) => Ok(()),
            _ => Err("Respuesta de dispositivo inesperada".into()),
        }
    }

    pub fn telemetry(&self) -> Result<Telemetry> {
        let mut cache = self.last.lock().map_err(|error| error.to_string())?;
        let mut reader = self.monitor.lock().map_err(|error| error.to_string())?;
        while let Ok(probe) = reader.pop() {
            cache.status = probe.status;
            cache.wave.copy_from_slice(&probe.wave);
            for (notes, preview) in cache.timeline.iter_mut().zip(probe.timeline) {
                notes.clear();
                notes.extend(preview.into_iter().flatten());
            }
            cache.recording_preview.clear();
            cache
                .recording_preview
                .extend(probe.recording_preview.into_iter().flatten());
            cache.metrics = probe.metrics;
        }
        Ok(cache.clone())
    }

    pub fn midi_sender(&self) -> Result<Producer<Command>> {
        self.midi
            .lock()
            .map_err(|error| error.to_string())?
            .take()
            .ok_or_else(|| "MIDI ya conectado".into())
    }
    pub fn return_midi(&self, midi: Producer<Command>) {
        if let Ok(mut slot) = self.midi.lock() {
            *slot = Some(midi);
        }
    }
}

pub fn diagnose(
    path: &std::path::Path,
    load_seconds: Option<u64>,
    buffer: Option<u32>,
) -> Result<()> {
    let stress = load_seconds.is_some();
    let target_voices = if stress { 32 } else { 3 };
    let mut project = if stress {
        aether_engine::diagnostics::polyphony_project()
    } else {
        Project {
            live: aether_engine::presets::factory()[0].patch,
            ..Project::default()
        }
    };
    project.volume = if stress { 0.16 } else { 0.28 };
    let run = (|| {
        let audio = Audio::start(
            Settings {
                buffer,
                ..Settings::default()
            },
            project,
        )?;
        let initial = audio.telemetry()?;
        if let Some(error) = initial.device.error {
            return Err(error);
        }
        audio.send(Command::Play { enabled: true })?;
        if !stress {
            for (id, note) in [48, 55, 62].into_iter().enumerate() {
                audio.send(Command::NoteOn {
                    note,
                    velocity: 0.6,
                    id: id as u32 + 1,
                })?;
            }
        }
        let deadline = Instant::now() + Duration::from_secs(load_seconds.unwrap_or(8));
        let mut peak = 0.0_f32;
        let mut occupied = 0;
        let mut max_cpu = 0.0_f32;
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(40));
            let sample = audio.telemetry()?;
            peak = peak.max(sample.status.peak[0]).max(sample.status.peak[1]);
            max_cpu = max_cpu.max(sample.metrics.cpu);
            occupied = occupied.max(sample.status.voices);
        }
        let end = audio.telemetry()?;
        audio.send(Command::Play { enabled: false })?;
        audio.send(Command::Panic)?;
        Ok::<_, String>(serde_json::json!({
            "device": end.device, "metrics": end.metrics, "transport_beats": end.status.transport.beat,
            "maximum_cpu_percent": max_cpu, "active_voices": occupied, "measured_peak": peak,
            "target_voices": target_voices,
            "signal_in_output_callback": peak > 0.001 && occupied == target_voices && end.metrics.frames > 0
        }))
    })();
    let result = match &run {
        Ok(data) => data.clone(),
        Err(error) => serde_json::json!({ "error": error, "signal_in_output_callback": false }),
    };
    std::fs::write(
        path,
        serde_json::to_vec_pretty(&result).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    run.and_then(|data| {
        if data["signal_in_output_callback"] == true {
            Ok(())
        } else {
            Err("No se detectó señal en WASAPI".into())
        }
    })
}

fn select(settings: &Settings) -> Result<(cpal::Device, StreamConfig, SampleFormat, DeviceInfo)> {
    let host = cpal::default_host();
    let device = match &settings.device {
        Some(requested) => host
            .output_devices()
            .map_err(|error| error.to_string())?
            .find(|device| device.name().is_ok_and(|name| name == *requested)),
        None => host.default_output_device(),
    }
    .ok_or_else(|| "No hay dispositivo de salida disponible".to_string())?;
    let default = device
        .default_output_config()
        .map_err(|error| error.to_string())?;
    let selected = if let Some(rate) = settings.rate {
        device
            .supported_output_configs()
            .map_err(|error| error.to_string())?
            .filter(|range| range.min_sample_rate().0 <= rate && range.max_sample_rate().0 >= rate)
            .filter_map(|range| range.try_with_sample_rate(SampleRate(rate)))
            .max_by_key(|config| {
                (
                    config.channels() == 2,
                    config.sample_format() == SampleFormat::F32,
                )
            })
            .ok_or_else(|| format!("El dispositivo no ofrece {rate} Hz"))?
    } else {
        default
    };
    let config = selected.config();
    let mut config = StreamConfig {
        buffer_size: match (settings.buffer, selected.buffer_size()) {
            (Some(size), cpal::SupportedBufferSize::Range { min, max })
                if (*min..=*max).contains(&size) =>
            {
                BufferSize::Fixed(size)
            }
            (Some(_), _) => return Err("El dispositivo no admite ese tamaño de búfer".into()),
            (None, _) => BufferSize::Default,
        },
        ..config
    };
    config.channels = config.channels.max(1);
    let info = DeviceInfo {
        name: device.name().unwrap_or_default(),
        backend: host.id().name().into(),
        sample_rate: config.sample_rate.0,
        input: false,
        error: None,
    };
    Ok((device, config, selected.sample_format(), info))
}

pub fn device_names() -> Result<Vec<String>> {
    Ok(cpal::default_host()
        .output_devices()
        .map_err(|error| error.to_string())?
        .filter_map(|device| device.name().ok())
        .collect())
}

fn output(
    device: cpal::Device,
    config: &StreamConfig,
    format: SampleFormat,
    work: Work,
    errors: Arc<AtomicU32>,
) -> Result<cpal::Stream> {
    fn typed<T>(
        device: &cpal::Device,
        config: &StreamConfig,
        mut work: Work,
        errors: Arc<AtomicU32>,
    ) -> Result<cpal::Stream>
    where
        T: SizedSample + cpal::FromSample<f32>,
    {
        let channels = usize::from(config.channels);
        device
            .build_output_stream(
                config,
                move |data: &mut [T], info| {
                    let stamp = info.timestamp();
                    let latency = stamp
                        .playback
                        .duration_since(&stamp.callback)
                        .map(|duration| duration.as_secs_f64());
                    work.callback(data, channels, latency);
                },
                move |_| {
                    errors.fetch_add(1, Relaxed);
                },
                None,
            )
            .map_err(|error| format!("WASAPI: {error}"))
    }
    macro_rules! formats {
        ($($format:ident => $sample:ty),+) => { match format {
            $(SampleFormat::$format => typed::<$sample>(&device, config, work, errors),)+
            _ => Err(format!("Formato de salida no compatible: {format:?}")),
        } };
    }
    formats!(F32 => f32, F64 => f64, I8 => i8, I16 => i16, I32 => i32, I64 => i64,
        U8 => u8, U16 => u16, U32 => u32, U64 => u64)
}

fn capture(
    rate: u32,
    tx: Producer<[f32; 2]>,
    errors: Arc<AtomicU32>,
) -> Result<Option<cpal::Stream>> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("No hay entrada de audio")?;
    let supported = device
        .default_input_config()
        .map_err(|error| error.to_string())?;
    let config = supported.config();
    fn input<T>(
        device: &cpal::Device,
        config: &StreamConfig,
        mut tx: Producer<[f32; 2]>,
        rate: u32,
        errors: Arc<AtomicU32>,
    ) -> Result<cpal::Stream>
    where
        T: SizedSample,
        f32: cpal::FromSample<T>,
    {
        let channels = usize::from(config.channels).max(1);
        let source_rate = config.sample_rate.0;
        let mut phase = 0.0;
        let ratio = f64::from(rate) / f64::from(source_rate);
        let mut old = [0.0; 2];
        device
            .build_input_stream(
                config,
                move |data: &[T], _| {
                    for frame in data.chunks_exact(channels) {
                        let current = [
                            frame[0].to_sample::<f32>(),
                            frame[if channels == 1 { 0 } else { 1 }].to_sample::<f32>(),
                        ];
                        phase += ratio;
                        while phase >= 1.0 {
                            phase -= 1.0;
                            let mix = (1.0 - phase / ratio).clamp(0.0, 1.0) as f32;
                            let _ = tx.push(std::array::from_fn(|i| {
                                old[i] + (current[i] - old[i]) * mix
                            }));
                        }
                        old = current;
                    }
                },
                move |_| {
                    errors.fetch_add(1, Relaxed);
                },
                None,
            )
            .map_err(|error| error.to_string())
    }
    let stream = match supported.sample_format() {
        SampleFormat::F32 => input::<f32>(&device, &config, tx, rate, errors),
        SampleFormat::I16 => input::<i16>(&device, &config, tx, rate, errors),
        SampleFormat::I32 => input::<i32>(&device, &config, tx, rate, errors),
        SampleFormat::U16 => input::<u16>(&device, &config, tx, rate, errors),
        _ => Err("Formato de entrada incompatible".into()),
    }?;
    stream.play().map_err(|error| error.to_string())?;
    Ok(Some(stream))
}
