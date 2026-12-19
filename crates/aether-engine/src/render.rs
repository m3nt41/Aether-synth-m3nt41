use crate::model::{bpm, Command, Project, TRACKS};
use crate::Engine;
use std::path::Path;

const RATE: u32 = 48_000;

pub fn render_frames(bpm_value: f32, bars: u16, rate: u32) -> u64 {
    (f64::from(bars) * 4.0 * 60.0 * f64::from(rate) / f64::from(bpm(bpm_value))).round() as u64
}

pub fn export_wav(
    path: impl AsRef<Path>,
    project: &Project,
    bars: u16,
    track: Option<usize>,
) -> hound::Result<()> {
    let mut project = project.clone();
    let mut max_release = 0.0_f32;
    for (i, layer) in project.tracks.iter_mut().enumerate() {
        if let Some(selected) = track {
            layer.mute = selected != i;
            layer.solo = false;
        }
        // The render is finite even when a track was deliberately frozen.
        layer.patch.freeze = false;
        if !layer.mute && (!layer.notes.is_empty() || layer.audio.is_some()) {
            max_release =
                max_release.max(layer.patch.sanitized().get(crate::model::Param::Release));
        }
    }
    assert_eq!(project.tracks.len(), TRACKS);
    let mut engine = Engine::new(RATE, &project);
    engine.command(Command::Metronome { enabled: false });
    engine.command(Command::Play { enabled: true });
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: RATE,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    let frames = render_frames(project.bpm, bars.clamp(1, 128), RATE);
    let tail_frames = ((max_release + 24.0) * RATE as f32) as u64;
    let mut quiet_since = 0;
    for frame in 0..frames + tail_frames {
        if frame == frames {
            engine.finish_playback();
        }
        let stereo = engine.sample([0.0; 2]);
        for sample in stereo {
            writer.write_sample((sample * 8_388_607.0).round() as i32)?;
        }
        if frame >= frames && stereo.iter().all(|sample| sample.abs() < 0.000_031_6) {
            quiet_since += 1;
            if quiet_since >= u64::from(RATE * 5) {
                break;
            }
        } else {
            quiet_since = 0;
        }
    }
    writer.finalize()
}
