use crate::model::{NoteEvent, Project};
use crate::presets::factory;

/// Reproducible eight-track workload for offline and device timing tests.
pub fn polyphony_project() -> Project {
    let presets = factory();
    let mut project = Project {
        polyphony: 32,
        ..Project::default()
    };
    for (track, lane) in project.tracks.iter_mut().enumerate() {
        lane.patch = presets[track].patch;
        lane.bars = 4;
        for root in [0, 4, 8, 12] {
            for (index, offset) in [0, 3, 7, 10].into_iter().enumerate() {
                lane.notes.push(NoteEvent {
                    note: 43 + offset + (track as u8 % 3) * 12,
                    track: track as u8,
                    beat: f64::from(root) + index as f64 * 0.08,
                    duration: 3.8,
                    velocity: 0.83,
                });
            }
        }
    }
    project
}
