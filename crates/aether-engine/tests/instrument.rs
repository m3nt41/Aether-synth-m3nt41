use aether_engine::model::{
    note_hz, Command, NoteEvent, Param, Patch, Project, RecordMode, Wave, LIVE,
};
use aether_engine::presets::factory;
use aether_engine::synth::Envelope;
use aether_engine::{export_wav, render_frames, Engine};

fn advance(engine: &mut Engine, frames: usize) -> f32 {
    let mut peak = 0.0_f32;
    for _ in 0..frames {
        for sample in engine.sample([0.0; 2]) {
            assert!(sample.is_finite());
            assert!(sample.abs() <= 0.960_001);
            peak = peak.max(sample.abs());
        }
    }
    engine.block_ended();
    peak
}
fn dry() -> Patch {
    let mut patch = Patch {
        wave_a: Wave::Sine,
        unison: 1,
        bypass: true,
        ..Patch::default()
    };
    for (param, value) in [
        (Param::Attack, 0.002),
        (Param::Release, 0.004),
        (Param::Sub, 0.0),
        (Param::OscMix, 0.0),
        (Param::Drift, 0.0),
        (Param::LfoPitch, 0.0),
    ] {
        patch.set(param, value);
    }
    patch
}

#[test]
fn midi_pitch_and_adsr_stage_duration() {
    assert!((note_hz(69) - 440.0).abs() < 0.001);
    assert!((note_hz(57) - 220.0).abs() < 0.001);
    assert!((note_hz(60) - 261.6256).abs() < 0.001);
    let mut patch = Patch::default();
    patch.set(Param::Attack, 0.008);
    patch.set(Param::Decay, 0.014);
    patch.set(Param::Sustain, 0.35);
    patch.set(Param::Release, 0.06);
    let mut env = Envelope::default();
    env.attack();
    let rate = 48_000.0;
    for _ in 0..383 {
        assert!(env.sample(&patch, rate) < 1.0);
    }
    assert!(env.sample(&patch, rate) > 0.999);
    for _ in 0..680 {
        env.sample(&patch, rate);
    }
    assert!((env.sample(&patch, rate) - 0.35).abs() < 0.002);
    env.release(0.06, rate);
    for _ in 0..2890 {
        env.sample(&patch, rate);
    }
    assert!(!env.active());
}

#[test]
fn actual_audio_has_a440_period_at_both_sample_rates() {
    for rate in [44_100, 48_000] {
        let mut engine = Engine::new(
            rate,
            &Project {
                live: dry(),
                ..Project::default()
            },
        );
        engine.command(Command::NoteOn {
            note: 69,
            id: 12,
            velocity: 1.0,
        });
        advance(&mut engine, 2000);
        let mut crossing = 0;
        let mut previous = 0.0;
        for _ in 0..rate {
            let sample = engine.sample([0.0; 2])[0];
            if previous < 0.0 && sample >= 0.0 {
                crossing += 1;
            }
            previous = sample;
        }
        assert!(
            (438..=442).contains(&crossing),
            "{rate} Hz: {crossing} zero crossings"
        );
    }
}

#[test]
fn voice_stealing_and_input_release_keep_held_state_bounded() {
    let mut engine = Engine::new(
        8000,
        &Project {
            live: dry(),
            ..Project::default()
        },
    );
    for i in 0..24 {
        engine.command(Command::NoteOn {
            note: 40 + i,
            velocity: 0.4,
            id: u32::from(i),
        });
    }
    assert_eq!(engine.status().voices, 16);
    engine.command(Command::Sustain { down: true });
    for i in 0..24 {
        engine.command(Command::NoteOff { id: i });
    }
    advance(&mut engine, 500);
    assert_eq!(engine.status().voices, 16);
    engine.command(Command::Sustain { down: false });
    advance(&mut engine, 500);
    assert_eq!(engine.status().voices, 0);
    engine.command(Command::Polyphony { voices: 32 });
    for i in 0..40 {
        engine.command(Command::NoteOn {
            note: 30 + i,
            velocity: 0.7,
            id: u32::from(i),
        });
    }
    assert_eq!(engine.status().voices, 32);
    engine.command(Command::ReleaseInput);
    advance(&mut engine, 300);
    assert_eq!(engine.status().voices, 0);
}

#[test]
fn tempo_changes_keep_beat_and_cross_boundary_notes_keep_duration() {
    let mut project = Project {
        bpm: 120.0,
        ..Project::default()
    };
    project.tracks[0].bars = 1;
    project.tracks[0].patch = dry();
    project.tracks[0].notes.push(NoteEvent {
        note: 60,
        track: 0,
        velocity: 1.0,
        beat: 3.75,
        duration: 0.75,
    });
    let mut engine = Engine::new(8000, &project);
    engine.command(Command::Play { enabled: true });
    assert!(advance(&mut engine, 15_000) < 0.0001);
    engine.command(Command::Bpm { bpm: 60.0 });
    assert!((engine.status().transport.beat - 3.75).abs() < 1e-8);
    assert!(advance(&mut engine, 5100) > 0.02);
    assert_eq!(engine.status().voices, 1);
    advance(&mut engine, 1100);
    assert_eq!(engine.status().voices, 0);
    assert!((engine.status().transport.beat - 4.525).abs() < 1e-8);
    assert!(advance(&mut engine, 25_800) < 0.0001);
    assert!(advance(&mut engine, 800) > 0.02);
    assert_eq!(render_frames(120.0, 4, 48_000), 384_000);
    assert_eq!(render_frames(60.0, 4, 44_100), 705_600);
}

#[test]
fn quantized_overdub_automation_undo_and_duplicate() {
    let mut project = Project {
        bpm: 120.0,
        live: dry(),
        ..Project::default()
    };
    project.tracks[0].bars = 1;
    project.tracks[0].patch = dry();
    project.tracks[0].notes.push(NoteEvent {
        note: 60,
        beat: 0.0,
        duration: 0.75,
        velocity: 0.8,
        track: 0,
    });
    let mut engine = Engine::new(8000, &project);
    engine.command(Command::Record {
        track: 0,
        mode: RecordMode::Overdub,
        count_in: 0,
        grid: 0.25,
    });
    advance(&mut engine, 1100);
    engine.command(Command::NoteOn {
        note: 65,
        velocity: 0.6,
        id: 331,
    });
    engine.command(Command::Param {
        track: 0,
        param: Param::Cutoff,
        value: 880.0,
    });
    advance(&mut engine, 1200);
    engine.command(Command::NoteOff { id: 331 });
    engine.command(Command::EndRecord);
    assert_eq!(engine.notes(0).len(), 2);
    assert_eq!(engine.notes(0)[1].beat, 0.25);
    assert_eq!(engine.notes(0)[1].duration, 0.25);
    assert_eq!(engine.automation(0)[0].beat, 0.25);
    engine.command(Command::Duplicate { from: 0, to: 1 });
    assert_eq!(engine.notes(1).len(), 2);
    assert_eq!(engine.notes(1)[1].track, 1);
    engine.command(Command::Undo { track: 0 });
    assert_eq!(engine.notes(0).len(), 1);
    assert!(engine.automation(0).is_empty());
    assert_eq!(engine.notes(1).len(), 2);
}

#[test]
fn quick_live_taps_sound_over_a_playing_loop_with_slow_presets() {
    for preset in factory()
        .into_iter()
        .filter(|preset| ["Astral Glide", "Ghost Signal"].contains(&preset.name))
    {
        let mut project = Project {
            live: preset.patch,
            ..Project::default()
        };
        project.tracks[0].patch = dry();
        project.tracks[0].notes.push(NoteEvent {
            note: 48,
            track: 0,
            beat: 0.0,
            duration: 2.0,
            velocity: 0.8,
        });
        let mut live = Engine::new(8000, &project);
        let mut backing = Engine::new(8000, &project);
        live.command(Command::TogglePlayback);
        backing.command(Command::TogglePlayback);
        for id in 1..=4 {
            live.command(Command::NoteOn {
                note: 60 + id as u8,
                id,
                velocity: 1.0,
            });
            live.command(Command::NoteOff { id });
            let mut difference = 0.0_f32;
            for _ in 0..240 {
                let played = live.sample([0.0; 2]);
                let baseline = backing.sample([0.0; 2]);
                difference = difference.max((played[0] - baseline[0]).abs());
            }
            assert!(difference > 0.0001, "{} tap {}", preset.name, id);
        }
        live.command(Command::TogglePlayback);
        assert!(!live.status().transport.playing);
        assert_eq!(live.status().transport.beat, 0.0);
        live.command(Command::Record {
            track: 0,
            mode: RecordMode::Overdub,
            count_in: 0,
            grid: 0.0,
        });
        live.command(Command::NoteOn {
            note: 64,
            id: 10,
            velocity: 1.0,
        });
        live.command(Command::NoteOff { id: 10 });
        live.command(Command::EndRecord);
        let recorded = live.notes(0).iter().find(|note| note.note == 64).unwrap();
        let seconds = recorded.duration * 60.0 / f64::from(project.bpm);
        assert!((seconds - 0.02).abs() < 1e-6);
    }
}

#[test]
fn many_pedaled_notes_do_not_drop_the_newest_keys() {
    let mut engine = Engine::new(
        8000,
        &Project {
            live: dry(),
            ..Project::default()
        },
    );
    engine.command(Command::Sustain { down: true });
    for id in 1..=128 {
        engine.command(Command::NoteOn {
            note: 40,
            id,
            velocity: 0.01,
        });
        engine.command(Command::NoteOff { id });
    }
    advance(&mut engine, 300);
    engine.command(Command::NoteOn {
        note: 84,
        id: 129,
        velocity: 1.0,
    });
    engine.command(Command::Sustain { down: false });
    assert!(advance(&mut engine, 250) > 0.03);
    assert_eq!(engine.status().voices, 1);
    engine.command(Command::NoteOff { id: 129 });
    advance(&mut engine, 250);
    assert_eq!(engine.status().voices, 0);
}

#[test]
fn finalizing_a_take_cuts_live_notes_and_leaves_the_transport_running() {
    let mut live = dry();
    live.set(Param::Release, 18.0);
    let mut project = Project {
        live,
        ..Project::default()
    };
    project.tracks[1].patch = dry();
    project.tracks[1].notes.push(NoteEvent {
        note: 64,
        track: 1,
        velocity: 1.0,
        beat: 1.0,
        duration: 0.3,
    });
    let mut engine = Engine::new(8000, &project);
    engine.command(Command::Record {
        track: 0,
        mode: RecordMode::Overdub,
        count_in: 0,
        grid: 0.0,
    });
    engine.command(Command::NoteOn {
        note: 60,
        id: 10,
        velocity: 1.0,
    });
    engine.command(Command::Sustain { down: true });
    assert!(advance(&mut engine, 1000) > 0.02);
    engine.command(Command::EndRecord);
    assert_eq!(engine.notes(0).len(), 1);
    assert!(engine.status().transport.playing);
    assert!(engine.status().transport.recording.is_none());
    advance(&mut engine, 41);
    assert_eq!(advance(&mut engine, 4900), 0.0);
    assert!(advance(&mut engine, 800) > 0.02);
}

#[test]
fn stop_commits_the_take_and_cuts_frozen_tails_without_altering_the_patch() {
    let mut live = dry();
    live.bypass = false;
    live.set(Param::Release, 18.0);
    live.set(Param::Reverb, 1.0);
    let mut engine = Engine::new(
        8000,
        &Project {
            live,
            ..Project::default()
        },
    );
    engine.command(Command::Record {
        track: 0,
        mode: RecordMode::Overdub,
        count_in: 0,
        grid: 0.0,
    });
    engine.command(Command::NoteOn {
        note: 60,
        id: 10,
        velocity: 1.0,
    });
    assert!(advance(&mut engine, 4000) > 0.02);
    live.freeze = true;
    engine.command(Command::Patch {
        track: LIVE,
        patch: live,
    });
    advance(&mut engine, 4000);
    engine.command(Command::Play { enabled: false });
    let status = engine.status();
    assert!(!status.transport.playing);
    assert!(status.transport.recording.is_none());
    assert_eq!(status.transport.beat, 0.0);
    assert!(status.live.freeze);
    assert_eq!(engine.notes(0).len(), 1);
    advance(&mut engine, 41);
    assert_eq!(advance(&mut engine, 1000), 0.0);
    engine.command(Command::Play { enabled: true });
    assert!(advance(&mut engine, 2000) > 0.02);
    engine.command(Command::Panic);
    assert!(!engine.status().transport.playing);
    assert_eq!(advance(&mut engine, 100), 0.0);
}

#[test]
fn audition_over_a_loop_and_stale_controls_leave_the_take_untouched() {
    let mut project = Project {
        bpm: 120.0,
        ..Project::default()
    };
    project.tracks[0].patch = dry();
    project.tracks[0].patch.set(Param::Cutoff, 800.0);
    project.tracks[0].notes.push(NoteEvent {
        note: 48,
        track: 0,
        beat: 0.0,
        duration: 1.0,
        velocity: 0.8,
    });
    let mut engine = Engine::new(8000, &project);
    engine.command(Command::Play { enabled: true });
    let mut audition = dry();
    audition.wave_a = Wave::Triangle;
    engine.command(Command::Patch {
        track: LIVE,
        patch: audition,
    });
    engine.command(Command::Param {
        track: LIVE,
        param: Param::Cutoff,
        value: 2000.0,
    });
    engine.command(Command::NoteOn {
        note: 72,
        id: 7,
        velocity: 1.0,
    });
    assert!(advance(&mut engine, 512) > 0.02);
    engine.command(Command::NoteOff { id: 7 });
    let automate = Command::RecordParam {
        track: 0,
        param: Param::Cutoff,
        value: 1600.0,
    };
    engine.command(automate);
    assert_eq!(engine.status().tracks[0].patch.get(Param::Cutoff), 800.0);
    assert_eq!(engine.notes(0).len(), 1);
    assert!(engine.automation(0).is_empty());

    engine.command(Command::RecordMonitored {
        track: 0,
        mode: RecordMode::Overdub,
        count_in: 1,
        grid: 0.0,
    });
    engine.command(automate);
    assert_eq!(engine.status().tracks[0].patch.get(Param::Cutoff), 800.0);
    advance(&mut engine, 16_001);
    engine.command(automate);
    engine.command(Command::EndRecord);
    engine.command(Command::RecordParam {
        track: 0,
        param: Param::Cutoff,
        value: 3200.0,
    });

    assert!(engine.status().transport.playing);
    assert_eq!(engine.notes(0)[0].note, 48);
    assert_eq!(engine.automation(0).len(), 1);
    assert_eq!(engine.automation(0)[0].value, 1600.0);
    assert_eq!(engine.status().live.get(Param::Cutoff), 2000.0);
}

#[test]
fn recording_a_second_layer_restarts_count_in_and_stop_keeps_both_takes() {
    let mut project = Project {
        bpm: 120.0,
        ..Project::default()
    };
    project.tracks[0].patch = dry();
    project.tracks[1].patch = dry();
    let mut engine = Engine::new(8000, &project);
    engine.command(Command::Record {
        track: 0,
        mode: RecordMode::Notes,
        count_in: 0,
        grid: 0.0,
    });
    engine.command(Command::NoteOn {
        note: 52,
        id: 1,
        velocity: 1.0,
    });
    advance(&mut engine, 1000);
    engine.command(Command::NoteOff { id: 1 });
    engine.command(Command::EndRecord);
    assert_eq!(engine.notes(0).len(), 1);

    engine.command(Command::Record {
        track: 1,
        mode: RecordMode::Notes,
        count_in: 1,
        grid: 0.0,
    });
    assert_eq!(engine.status().transport.beat, -4.0);
    assert_eq!(engine.status().transport.count_in, 4.0);
    assert!(advance(&mut engine, 500) > 0.01); // Audible count-in.
    assert_eq!(engine.status().tracks[0].level, 0.0);
    assert!(engine.recording_preview::<4>().iter().all(Option::is_none));
    advance(&mut engine, 15_500);

    engine.command(Command::NoteOn {
        note: 60,
        id: 2,
        velocity: 0.75,
    });
    let before = engine.recording_preview::<4>()[0].unwrap();
    advance(&mut engine, 1600);
    let after = engine.recording_preview::<4>()[0].unwrap();
    assert_eq!(before.track, 1);
    assert!(before.beat < 1e-8);
    assert!(after.duration > before.duration);
    assert!(engine.notes(1).is_empty());
    engine.command(Command::Play { enabled: false });

    assert_eq!(engine.notes(0)[0].note, 52);
    assert_eq!(engine.notes(1)[0].note, 60);
    assert!((engine.notes(1)[0].duration - after.duration).abs() < 1e-8);
    assert!(!engine.status().transport.playing);
    assert!(engine.recording_preview::<4>().iter().all(Option::is_none));
}

#[test]
fn an_empty_replacement_and_a_cancelled_count_in_keep_the_original_clip() {
    let mut project = Project::default();
    project.tracks[0].notes.push(NoteEvent {
        note: 50,
        track: 0,
        beat: 0.0,
        duration: 0.5,
        velocity: 0.6,
    });
    let mut engine = Engine::new(8000, &project);
    let record = |count_in| Command::Record {
        track: 0,
        mode: RecordMode::Notes,
        count_in,
        grid: 0.0,
    };
    engine.command(record(0));
    advance(&mut engine, 300);
    engine.command(Command::Play { enabled: false });
    assert_eq!(engine.notes(0)[0].note, 50);
    assert!(!engine.status().tracks[0].undo);

    engine.command(record(1));
    engine.command(record(1));
    assert_eq!(engine.notes(0)[0].note, 50);
    assert!(!engine.status().transport.playing);
    assert!(engine.status().transport.recording.is_none());
}

#[test]
fn count_in_audio_capture_and_undo() {
    let mut project = Project {
        bpm: 120.0,
        live: dry(),
        ..Project::default()
    };
    project.tracks[2].bars = 1;
    let mut engine = Engine::new(8000, &project);
    engine.command(Command::Record {
        track: 2,
        mode: RecordMode::Audio,
        count_in: 1,
        grid: 0.0,
    });
    advance(&mut engine, 16_000);
    assert!(engine.audio(2).is_empty());
    for _ in 0..300 {
        engine.sample([0.2, -0.1]);
    }
    engine.command(Command::EndRecord);
    assert_eq!(engine.audio(2).len(), 300);
    assert!((engine.audio(2)[80][0] - 0.14).abs() < 0.001);
    engine.command(Command::Undo { track: 2 });
    assert!(engine.audio(2).is_empty());
}

#[test]
fn automatic_take_end_cuts_the_live_instrument_even_with_a_held_note() {
    let mut project = Project {
        bpm: 250.0,
        live: dry(),
        ..Project::default()
    };
    project.tracks[0].bars = 1;
    project.tracks[0].mute = true;
    project.tracks[0].patch = project.live;

    for mode in [RecordMode::Notes, RecordMode::Audio] {
        let rate = 8_000;
        let mut engine = Engine::new(rate, &project);
        engine.command(Command::RecordMonitored {
            track: 0,
            mode,
            count_in: 0,
            grid: 0.0,
        });
        engine.command(Command::NoteOn {
            note: 60,
            velocity: 0.8,
            id: 1,
        });
        let cycle = render_frames(project.bpm, 1, rate) as usize;
        assert!(advance(&mut engine, cycle) > 0.01);
        advance(&mut engine, 64);
        assert!(engine.status().transport.playing);
        assert!(engine.status().transport.recording.is_none());
        assert_eq!(advance(&mut engine, 64), 0.0);
        if mode == RecordMode::Audio {
            assert_eq!(engine.audio(0).len(), cycle);
            assert!(engine.audio(0).iter().any(|frame| frame[0].abs() > 0.01));
        } else {
            assert_eq!(engine.notes(0).len(), 1);
            assert!((engine.notes(0)[0].duration - 4.0).abs() < 1e-9);
        }
    }
}

#[test]
fn patches_round_trip_and_all_factory_presets_generate_finite_output() {
    let mut engine = Engine::new(48_000, &Project::default());
    let mut levels = Vec::new();
    for preset in factory() {
        let json = serde_json::to_string(&preset.patch).unwrap();
        let patch: Patch = serde_json::from_str(&json).unwrap();
        assert_eq!(patch.values, preset.patch.values);
        engine.command(Command::Panic);
        engine.command(Command::Patch { track: LIVE, patch });
        engine.command(Command::NoteOn {
            note: 53,
            velocity: 0.8,
            id: 1,
        });
        let level = advance(&mut engine, 24_000);
        assert!(level > 0.001, "{}", preset.name);
        levels.push((level * 100_000.0) as u32);
    }
    levels.sort_unstable();
    levels.dedup();
    assert!(levels.len() >= 13);
}

#[test]
fn wav_contains_stereo_pcm_and_rendered_tail() {
    let mut project = Project {
        bpm: 250.0,
        ..Project::default()
    };
    let mut patch = dry();
    patch.bypass = false;
    patch.set(Param::Reverb, 0.6);
    patch.set(Param::Shimmer, 0.35);
    patch.set(Param::Release, 0.7);
    project.tracks[0].patch = patch;
    project.tracks[0].bars = 1;
    project.tracks[0].notes.push(NoteEvent {
        note: 62,
        beat: 3.0,
        duration: 1.5,
        velocity: 0.8,
        track: 0,
    });
    let path = std::env::temp_dir().join(format!("aether-test-{}.wav", std::process::id()));
    export_wav(&path, &project, 1, Some(0)).unwrap();
    let mut wav = hound::WavReader::open(&path).unwrap();
    assert_eq!(wav.spec().bits_per_sample, 24);
    assert_eq!(wav.spec().channels, 2);
    assert_eq!(wav.spec().sample_rate, 48_000);
    let frames = render_frames(project.bpm, 1, 48_000) as usize;
    assert!(wav.duration() > frames as u32);
    let peak = wav
        .samples::<i32>()
        .skip(frames * 2)
        .take(48_000)
        .map(|sample| sample.unwrap().abs())
        .max()
        .unwrap();
    assert!(peak > 1000);
    drop(wav);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn four_bar_beyond_time_take_exports_the_same_samples_as_clip_playback() {
    let mut patch = factory()
        .into_iter()
        .find(|preset| preset.name == "Beyond Time")
        .unwrap()
        .patch;
    patch.freeze = true;
    let mut project = Project {
        bpm: 80.0,
        live: patch,
        ..Project::default()
    };
    project.tracks[0].patch = patch;
    let rate = 48_000;
    let mut recorder = Engine::new(rate, &project);
    recorder.command(Command::RecordMonitored {
        track: 0,
        mode: RecordMode::Notes,
        count_in: 1,
        grid: 0.25,
    });
    let beat = rate as usize * 60 / project.bpm as usize;
    advance(&mut recorder, 4 * beat);
    for (id, note, hold, gap) in [(1, 60, 23, 2), (2, 62, 17, 3), (3, 64, 13, 6)] {
        recorder.command(Command::NoteOn {
            note,
            velocity: 0.78,
            id,
        });
        advance(&mut recorder, hold * beat / 4);
        recorder.command(Command::NoteOff { id });
        advance(&mut recorder, gap * beat / 4);
    }
    advance(&mut recorder, 1);
    project.tracks[0].notes = recorder.notes(0).to_vec();
    let notes: Vec<_> = project.tracks[0]
        .notes
        .iter()
        .map(|event| (event.note, event.beat, event.duration))
        .collect();
    assert_eq!(
        notes,
        [(60, 0.0, 5.75), (62, 6.25, 4.25), (64, 11.25, 3.25)]
    );

    let path = std::env::temp_dir().join(format!("aether-four-bars-{}.wav", std::process::id()));
    export_wav(&path, &project, 4, None).unwrap();
    let mut wav = hound::WavReader::open(&path).unwrap();
    let frames = render_frames(project.bpm, 4, rate);
    assert!(u64::from(wav.duration()) > frames);
    let mut playback = Engine::new(rate, &project);
    playback.command(Command::Play { enabled: true });
    let mut samples = wav.samples::<i32>();
    for _ in 0..frames {
        for sample in playback.sample([0.0; 2]) {
            assert_eq!(
                samples.next().unwrap().unwrap(),
                (sample * 8_388_607.0).round() as i32
            );
        }
    }
    drop(wav);
    std::fs::remove_file(path).unwrap();
}
