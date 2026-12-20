use crate::audio::{self, Audio, Settings, Telemetry};
use aether_engine::model::{Command, Patch, Project, RecordMode, LIVE, TRACKS};
use aether_engine::{export_wav, presets};
use midir::{MidiInput, MidiInputConnection};
use rtrb::Producer;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use tauri::{Manager, State};

type Result<T> = std::result::Result<T, String>;
static TEMP_ID: AtomicU64 = AtomicU64::new(0);
type MidiSender = Arc<Mutex<Option<Producer<Command>>>>;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct UserPreset {
    name: String,
    description: String,
    patch: Patch,
}

struct Desktop {
    audio: RwLock<Audio>,
    names: Mutex<Project>,
    midi: Mutex<Option<MidiInputConnection<MidiSender>>>,
    files: Mutex<()>,
    folder: PathBuf,
}
impl Desktop {
    fn audio(&self) -> Result<std::sync::RwLockReadGuard<'_, Audio>> {
        self.audio.read().map_err(message)
    }
    fn names(&self) -> Result<MutexGuard<'_, Project>> {
        self.names.lock().map_err(message)
    }
    fn snapshot(&self) -> Result<Project> {
        let names = self.names()?;
        self.audio()?.snapshot(&names)
    }
}
fn message(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path, limit: u64) -> Result<T> {
    let input = File::open(path).map_err(message)?;
    if input.metadata().map_err(message)?.len() > limit {
        return Err("El archivo supera el límite admitido".into());
    }
    serde_json::from_reader(BufReader::new(input)).map_err(message)
}

fn atomic_write(path: &Path, write: impl FnOnce(&Path, File) -> Result<()>) -> Result<()> {
    let directory = path.parent().ok_or("Ruta de destino inválida")?;
    let serial = TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let temporary = directory.join(format!(".aether-{}-{serial}.tmp", std::process::id()));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(message)?;
    let result =
        write(&temporary, file).and_then(|()| fs::rename(&temporary, path).map_err(message));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    atomic_write(path, |_temporary, file| {
        let mut writer = BufWriter::new(file);
        serde_json::to_writer(&mut writer, value).map_err(message)?;
        writer.flush().map_err(message)?;
        writer.get_ref().sync_all().map_err(message)
    })
}

fn custom_presets(folder: &Path) -> Result<Vec<UserPreset>> {
    let path = folder.join("presets.json");
    match read_json(&path, 4 * 1024 * 1024) {
        Ok(value) => Ok(value),
        Err(_) if !path.exists() => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

#[derive(Serialize)]
struct Library {
    factory: [presets::Preset; 15],
    custom: Vec<UserPreset>,
    track_names: [String; TRACKS],
    track_presets: [String; TRACKS],
    track_preset_bases: [Option<Patch>; TRACKS],
    live_preset: String,
    live_preset_base: Option<Patch>,
}

#[tauri::command]
fn event(event: Command, state: State<'_, Desktop>) -> Result<()> {
    let mut names = match event {
        Command::Duplicate { from, to } if from < TRACKS && to < TRACKS => Some(state.names()?),
        Command::Patch { track, .. } | Command::Param { track, .. } if track != LIVE => {
            return Err("Selecciona Grabar para editar el sonido de una toma".into());
        }
        Command::Record { .. } | Command::RecordMonitored { .. } => {
            return Err("Usa Grabar para iniciar una toma".into());
        }
        _ => None,
    };
    state.audio()?.send(event)?;
    if let (Some(names), Command::Duplicate { from, to }) = (&mut names, event) {
        names.tracks[to].preset = names.tracks[from].preset.clone();
        names.tracks[to].preset_base = names.tracks[from].preset_base;
    }
    Ok(())
}

#[tauri::command]
fn telemetry(state: State<'_, Desktop>) -> Result<Telemetry> {
    state.audio()?.telemetry()
}

#[tauri::command]
fn library(state: State<'_, Desktop>) -> Result<Library> {
    let project = state.names()?;
    Ok(Library {
        factory: presets::factory(),
        custom: custom_presets(&state.folder)?,
        track_names: std::array::from_fn(|i| project.tracks[i].name.clone()),
        track_presets: std::array::from_fn(|i| project.tracks[i].preset.clone()),
        track_preset_bases: std::array::from_fn(|i| project.tracks[i].preset_base),
        live_preset: project.live_preset.clone(),
        live_preset_base: project.live_preset_base,
    })
}

#[tauri::command]
fn select_preset(
    name: String,
    patch: Patch,
    preset_base: Patch,
    state: State<'_, Desktop>,
) -> Result<()> {
    let mut names = state.names()?;
    state.audio()?.send(Command::Patch { track: LIVE, patch })?;
    names.live_preset = name.chars().take(80).collect();
    names.live_preset_base = Some(preset_base.sanitized());
    Ok(())
}

#[tauri::command]
async fn record_take(
    track: usize,
    mode: RecordMode,
    count_in: u8,
    grid: f64,
    app: tauri::AppHandle,
) -> Result<()> {
    if track >= TRACKS {
        return Err("Pista inválida".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Desktop>();
        let _guard = state.files.lock().map_err(message)?;
        let mut names = state.names()?;
        if state.audio()?.record(track, mode, count_in, grid)? {
            names.tracks[track].preset = names.live_preset.clone();
            names.tracks[track].preset_base = names.live_preset_base;
        }
        Ok(())
    })
    .await
    .map_err(message)?
}

#[tauri::command]
fn save_preset(
    name: String,
    description: String,
    patch: Patch,
    state: State<'_, Desktop>,
) -> Result<()> {
    let _guard = state.files.lock().map_err(message)?;
    let name: String = name.trim().chars().take(80).collect();
    if name.is_empty() {
        return Err("Escribe un nombre para el preset".into());
    }
    if presets::factory()
        .iter()
        .any(|preset| preset.name.eq_ignore_ascii_case(&name))
    {
        return Err("Elige un nombre distinto de los presets de fábrica".into());
    }
    let mut saved = custom_presets(&state.folder)?;
    if saved
        .iter()
        .any(|preset| preset.name.eq_ignore_ascii_case(&name))
    {
        return Err("Ya existe un preset con ese nombre".into());
    }
    if saved.len() >= 512 {
        return Err("La biblioteca admite hasta 512 presets personalizados".into());
    }
    saved.push(UserPreset {
        name,
        description: description.trim().chars().take(280).collect(),
        patch: patch.sanitized(),
    });
    fs::create_dir_all(&state.folder).map_err(message)?;
    write_json(&state.folder.join("presets.json"), &saved)
}

#[tauri::command]
fn name_track(track: usize, name: String, state: State<'_, Desktop>) -> Result<()> {
    if track >= TRACKS {
        return Err("Pista inválida".into());
    }
    let name: String = name.trim().chars().take(72).collect();
    if name.is_empty() {
        return Err("Escribe un nombre para la pista".into());
    }
    state.names()?.tracks[track].name = name;
    Ok(())
}

#[tauri::command]
async fn save_project(path: PathBuf, app: tauri::AppHandle) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Desktop>();
        let _guard = state.files.lock().map_err(message)?;
        write_json(&path, &state.snapshot()?)
    })
    .await
    .map_err(message)?
}

#[tauri::command]
async fn open_project(path: PathBuf, app: tauri::AppHandle) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Desktop>();
        let _guard = state.files.lock().map_err(message)?;
        let project: Project = read_json(&path, 384 * 1024 * 1024)?;
        if project.version != 1 {
            return Err(format!(
                "Versión de proyecto incompatible: {}",
                project.version
            ));
        }
        let mut names = state.names()?;
        state.audio()?.load(&project)?;
        names.live_preset = project.live_preset;
        let factory = presets::factory();
        let custom = custom_presets(&state.folder).unwrap_or_default();
        let preset_base = |name: &str, saved: Option<Patch>, patch: Patch| {
            saved
                .or_else(|| {
                    factory
                        .iter()
                        .find(|preset| preset.name == name)
                        .map(|preset| preset.patch)
                })
                .or_else(|| {
                    custom
                        .iter()
                        .find(|preset| preset.name == name)
                        .map(|preset| preset.patch)
                })
                .unwrap_or(patch)
                .sanitized()
        };
        names.live_preset_base = Some(preset_base(
            &names.live_preset,
            project.live_preset_base,
            project.live,
        ));
        for (track, loaded) in names.tracks.iter_mut().zip(project.tracks) {
            track.name = loaded.name;
            track.preset = loaded.preset;
            track.preset_base = Some(preset_base(&track.preset, loaded.preset_base, loaded.patch));
        }
        Ok(())
    })
    .await
    .map_err(message)?
}

#[tauri::command]
async fn suggest_wav_path(last_path: Option<PathBuf>, app: tauri::AppHandle) -> Result<PathBuf> {
    tauri::async_runtime::spawn_blocking(move || {
        let folder = last_path
            .as_deref()
            .and_then(Path::parent)
            .filter(|path| path.is_dir())
            .map(Path::to_path_buf)
            .or_else(|| app.path().desktop_dir().ok().filter(|path| path.is_dir()))
            .or_else(|| app.path().document_dir().ok().filter(|path| path.is_dir()));
        match folder {
            Some(folder) => available_wav_path(&folder).map_err(message),
            None => Ok(PathBuf::from("Aether.wav")),
        }
    })
    .await
    .map_err(message)?
}

fn available_wav_path(folder: &Path) -> std::io::Result<PathBuf> {
    let mut suffix = 0_u64;
    loop {
        let path = if suffix == 0 {
            folder.join("Aether.wav")
        } else {
            folder.join(format!("Aether({suffix}).wav"))
        };
        match fs::symlink_metadata(&path) {
            Ok(_) => suffix += 1,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(path),
            Err(error) => return Err(error),
        }
    }
}

#[tauri::command]
async fn render(
    path: PathBuf,
    bars: u16,
    track: Option<usize>,
    app: tauri::AppHandle,
) -> Result<()> {
    if track.is_some_and(|track| track >= TRACKS) {
        return Err("Pista inválida".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Desktop>();
        let _guard = state.files.lock().map_err(message)?;
        let project = state.snapshot()?;
        atomic_write(&path, |temporary, file| {
            drop(file);
            export_wav(temporary, &project, bars, track).map_err(message)?;
            OpenOptions::new()
                .write(true)
                .open(temporary)
                .and_then(|file| file.sync_all())
                .map_err(message)
        })
    })
    .await
    .map_err(message)?
}

#[tauri::command]
fn audio_devices() -> Result<Vec<String>> {
    audio::device_names()
}

#[tauri::command]
async fn audio_settings(settings: Settings, app: tauri::AppHandle) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Desktop>();
        let _guard = state.files.lock().map_err(message)?;
        let project = state.snapshot()?;
        let new_audio = Audio::start(settings, project)?;
        let info = new_audio.telemetry()?.device;
        if info.name == "Salida no disponible" {
            return Err(info.error.unwrap_or_else(|| "Salida no disponible".into()));
        }
        let mut midi = state.midi.lock().map_err(message)?;
        *midi = None;
        *state.audio.write().map_err(message)? = new_audio;
        Ok(())
    })
    .await
    .map_err(message)?
}

#[tauri::command]
fn midi_devices() -> Result<Vec<String>> {
    let input = MidiInput::new("AETHER SYNTH").map_err(message)?;
    Ok(input
        .ports()
        .iter()
        .map(|port| input.port_name(port).unwrap_or_else(|_| "MIDI".into()))
        .collect())
}

#[tauri::command]
fn midi_select(port: Option<usize>, state: State<'_, Desktop>) -> Result<()> {
    let mut midi = state.midi.lock().map_err(message)?;
    let audio = state.audio()?;
    if let Some(connection) = midi.take() {
        let (_, slot) = connection.close();
        if let Some(sender) = slot.lock().map_err(message)?.take() {
            audio.return_midi(sender);
        }
        audio.send(Command::ReleaseInput)?;
    }
    if let Some(index) = port {
        let mut input = MidiInput::new("AETHER SYNTH").map_err(message)?;
        input.ignore(midir::Ignore::All);
        let selected = input
            .ports()
            .get(index)
            .cloned()
            .ok_or("Puerto MIDI no disponible")?;
        let slot = Arc::new(Mutex::new(Some(audio.midi_sender()?)));
        match input.connect(
            &selected,
            "AETHER SYNTH input",
            |_, packet, slot| {
                if let Some(command) = midi_command(packet) {
                    if let Ok(mut sender) = slot.try_lock() {
                        if let Some(sender) = sender.as_mut() {
                            let _ = sender.push(command);
                        }
                    }
                }
            },
            Arc::clone(&slot),
        ) {
            Ok(connection) => *midi = Some(connection),
            Err(error) => {
                if let Some(sender) = slot.lock().map_err(message)?.take() {
                    audio.return_midi(sender);
                }
                return Err(message(error));
            }
        }
    }
    Ok(())
}

fn midi_command(packet: &[u8]) -> Option<Command> {
    let &[status, data, value, ..] = packet else {
        return None;
    };
    let id = 0x10000 + u32::from(status & 0x0F) * 128 + u32::from(data);
    match (status & 0xF0, data, value) {
        (0x90, _, 1..=127) => Some(Command::NoteOn {
            note: data,
            id,
            velocity: f32::from(value) / 127.0,
        }),
        (0x90 | 0x80, _, _) => Some(Command::NoteOff { id }),
        (0xB0, 64, _) => Some(Command::Sustain { down: value >= 64 }),
        (0xB0, 120 | 123, _) => Some(Command::ReleaseInput),
        (0xE0, _, _) => Some(Command::Bend {
            semitones: f32::from(i16::from(value) * 128 + i16::from(data) - 8192) / 4096.0,
        }),
        _ => None,
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let mut project = Project {
                live: presets::factory()[0].patch,
                ..Project::default()
            };
            for track in &mut project.tracks {
                track.patch = project.live;
            }
            let folder = app.path().app_data_dir()?;
            let audio = Audio::start(Settings::default(), project.clone())
                .or_else(|error| Audio::offline(project.clone(), error))
                .map_err(std::io::Error::other)?;
            app.manage(Desktop {
                audio: RwLock::new(audio),
                names: Mutex::new(project),
                midi: Mutex::new(None),
                files: Mutex::new(()),
                folder,
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Focused(false)) {
                let state = window.state::<Desktop>();
                if let Ok(audio) = state.audio() {
                    let _ = audio.send(Command::ReleaseInput);
                };
            }
        })
        .invoke_handler(tauri::generate_handler![
            event,
            telemetry,
            library,
            select_preset,
            record_take,
            save_preset,
            name_track,
            save_project,
            open_project,
            suggest_wav_path,
            render,
            audio_devices,
            audio_settings,
            midi_devices,
            midi_select
        ])
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar AETHER SYNTH");
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_engine::model::{NoteEvent, Param};

    #[test]
    fn wav_suggestion_uses_the_first_free_name_in_the_destination() {
        let folder = std::env::temp_dir().join(format!("aether-wav-names-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let base = folder.join("Aether.wav");
        let first = folder.join("Aether(1).wav");
        let second = folder.join("Aether(2).wav");
        let third = folder.join("Aether(3).wav");
        assert_eq!(available_wav_path(&folder).unwrap(), base);
        fs::write(&base, b"previous export").unwrap();
        assert_eq!(available_wav_path(&folder).unwrap(), first);
        fs::create_dir(&first).unwrap();
        fs::write(&third, b"another export").unwrap();
        assert_eq!(available_wav_path(&folder).unwrap(), second);
        assert_eq!(fs::read(&base).unwrap(), b"previous export");
        fs::remove_file(base).unwrap();
        fs::remove_dir(first).unwrap();
        fs::remove_file(third).unwrap();
        fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn arming_a_take_copies_the_live_sound_only_into_an_empty_layer() {
        let mut project = Project::default();
        project.live.set(Param::Fm, 2.0);
        project.tracks[0].patch.set(Param::Fm, 0.5);
        project.tracks[0].notes.push(NoteEvent {
            note: 52,
            track: 0,
            beat: 0.0,
            duration: 1.0,
            velocity: 0.8,
        });
        let audio = Audio::offline(project.clone(), "Prueba offline".into()).unwrap();

        assert!(!audio.record(0, RecordMode::Notes, 0, 0.0).unwrap());
        assert!(!audio.record(1, RecordMode::Notes, 0, 0.0).unwrap());
        audio.send(Command::EndRecord).unwrap();
        assert!(audio.record(1, RecordMode::Notes, 0, 0.0).unwrap());
        audio.send(Command::EndRecord).unwrap();

        let result = audio.snapshot(&project).unwrap();
        assert_eq!(result.tracks[0].patch.get(Param::Fm), 0.5);
        assert_eq!(result.tracks[0].notes[0].note, 52);
        assert_eq!(result.tracks[1].patch.get(Param::Fm), 2.0);
    }

    #[test]
    fn midi_dispatches_velocity_zero_pedal_and_pitch_bend() {
        assert!(matches!(
            midi_command(&[0x92, 64, 100]),
            Some(Command::NoteOn {
                id: 65_856,
                note: 64,
                ..
            })
        ));
        assert!(matches!(
            midi_command(&[0x92, 64, 0]),
            Some(Command::NoteOff { id: 65_856 })
        ));
        assert!(matches!(
            midi_command(&[0xB0, 64, 127]),
            Some(Command::Sustain { down: true })
        ));
        assert!(matches!(
            midi_command(&[0xE0, 0, 64]),
            Some(Command::Bend { semitones: 0.0 })
        ));
        assert!(midi_command(&[0xF8]).is_none());
    }

    #[test]
    fn project_round_trip_and_replace_via_desktop_exchange() {
        let audio = Audio::offline(Project::default(), "Prueba offline".into()).unwrap();
        let mut project = Project {
            bpm: 93.0,
            polyphony: 32,
            ..Project::default()
        };
        project.tracks[0].patch.set(Param::Fm, 1.2);
        let mut base = Patch::default();
        base.set(Param::Fm, 0.4);
        project.live_preset_base = Some(base);
        project.tracks[0].preset_base = Some(base);
        project.tracks[0].notes.push(NoteEvent {
            note: 64,
            track: 0,
            beat: 1.25,
            duration: 2.0,
            velocity: 0.8,
        });
        audio.load(&project).unwrap();
        let snapshot = audio.snapshot(&project).unwrap();
        let path = std::env::temp_dir().join(format!("aether-project-{}.json", std::process::id()));
        write_json(&path, &snapshot).unwrap();
        write_json(&path, &snapshot).unwrap();
        let reopened: Project = read_json(&path, 1024 * 1024).unwrap();
        assert_eq!(reopened.bpm, 93.0);
        assert_eq!(reopened.polyphony, 32);
        assert_eq!(reopened.tracks[0].patch.get(Param::Fm), 1.2);
        assert_eq!(reopened.tracks[0].preset_base.unwrap().get(Param::Fm), 0.4);
        assert_eq!(reopened.live_preset_base.unwrap().get(Param::Fm), 0.4);
        assert_eq!(reopened.tracks[0].notes[0].beat, 1.25);
        fs::remove_file(path).unwrap();
    }
}
