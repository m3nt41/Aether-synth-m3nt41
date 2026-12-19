use crate::model::{Filter, Glide, Param as P, Patch, Wave};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Preset {
    pub name: &'static str,
    pub description: &'static str,
    pub patch: Patch,
}
fn with(
    name: &'static str,
    description: &'static str,
    mut patch: Patch,
    values: &[(P, f32)],
) -> Preset {
    for &(param, value) in values {
        patch.set(param, value);
    }
    Preset {
        name,
        description,
        patch,
    }
}

pub fn factory() -> [Preset; 15] {
    use Wave::*;
    use P::*;
    let base = Patch::default();
    [
        with(
            "Celestial Drift",
            "Pad de triángulos y sierra con un oleaje armónico lento.",
            base,
            &[
                (Attack, 1.45),
                (Release, 4.2),
                (LfoFilter, 1.6),
                (Chorus, 0.32),
                (Reverb, 0.59),
                (Shimmer, 0.17),
            ],
        ),
        with(
            "Ghost Signal",
            "Ruido rosa filtrado que silba entre ecos estrechos.",
            Patch {
                wave_a: Pink,
                wave_b: Sine,
                filter: Filter::Band,
                ..base
            },
            &[
                (OscMix, 0.48),
                (Cutoff, 860.0),
                (Resonance, 0.81),
                (Phaser, 0.6),
                (LfoFilter, 2.3),
                (Delay, 0.49),
                (Attack, 0.85),
            ],
        ),
        with(
            "Astral Glide",
            "Solista legato de seno y triángulo con barridos largos.",
            Patch {
                wave_a: Sine,
                wave_b: Triangle,
                mono: true,
                glide: Glide::Legato,
                ..base
            },
            &[
                (GlideTime, 0.87),
                (Fm, 0.8),
                (FmRatio, 1.5),
                (Attack, 0.14),
                (Release, 2.3),
                (Delay, 0.51),
                (LfoPitch, 0.09),
            ],
        ),
        with(
            "Event Horizon",
            "Drone grave con rugosidad, caída inicial y filtro resonante.",
            Patch {
                wave_a: Saw,
                wave_b: Square,
                unison: 3,
                ..base
            },
            &[
                (Attack, 4.4),
                (Release, 5.9),
                (Cutoff, 390.0),
                (Resonance, 0.68),
                (Sub, 0.64),
                (Drive, 0.38),
                (PitchEnv, 4.0),
                (PitchDecay, 3.2),
                (LfoRate, 0.035),
            ],
        ),
        with(
            "Frozen Ocean",
            "Cristal FM sobre una corriente de ruido y reflejos agudos.",
            Patch {
                wave_a: Sine,
                wave_b: White,
                filter: Filter::High,
                ..base
            },
            &[
                (Cutoff, 210.0),
                (Fm, 1.35),
                (FmRatio, 3.51),
                (OscMix, 0.075),
                (Attack, 2.1),
                (Reverb, 0.78),
                (Shimmer, 0.47),
            ],
        ),
        with(
            "Dream Sequence",
            "Arpegio de octavas y quintas con ecos desplazados a tres corcheas.",
            Patch {
                wave_a: Triangle,
                wave_b: Square,
                ..base
            },
            &[
                (Arp, 1.0),
                (ArpBeats, 0.5),
                (Attack, 0.034),
                (Decay, 0.28),
                (Sustain, 0.31),
                (LfoAmp, 0.9),
                (LfoRate, 1.74),
                (Tremolo, 0.42),
                (DelayBeats, 0.75),
                (Delay, 0.66),
                (Feedback, 0.66),
            ],
        ),
        with(
            "Ethereal Voices",
            "Coro sintético de formantes suaves y vibrato difuso.",
            Patch {
                wave_a: Saw,
                wave_b: Triangle,
                filter: Filter::Band,
                unison: 4,
                ..base
            },
            &[
                (OscMix, 0.51),
                (Cutoff, 660.0),
                (Resonance, 0.67),
                (Attack, 1.31),
                (Drift, 0.17),
                (LfoFilter, 0.84),
                (Chorus, 0.43),
                (Reverb, 0.47),
            ],
        ),
        with(
            "Dark Matter",
            "Bajo subarmónico con ataque de pitch breve y cuerpo saturado.",
            Patch {
                wave_a: Sine,
                wave_b: Square,
                unison: 1,
                ..base
            },
            &[
                (Sub, 0.89),
                (Attack, 0.018),
                (PitchEnv, 12.0),
                (PitchDecay, 0.093),
                (Cutoff, 420.0),
                (Drive, 0.46),
                (Reverb, 0.13),
                (Chorus, 0.0),
                (Delay, 0.0),
            ],
        ),
        with(
            "Lunar Echoes",
            "Campana de parciales inarmónicos y repeticiones alternadas.",
            Patch {
                wave_a: Sine,
                wave_b: Sine,
                unison: 1,
                ..base
            },
            &[
                (Fm, 2.8),
                (FmRatio, 2.72),
                (Attack, 0.008),
                (Decay, 1.28),
                (Sustain, 0.06),
                (Release, 1.7),
                (Delay, 0.65),
                (Feedback, 0.69),
                (DelayBeats, 1.25),
            ],
        ),
        with(
            "Infinite Bloom",
            "Acordes de ascenso lento que dejan un halo de octava.",
            Patch {
                wave_a: Triangle,
                wave_b: Sine,
                glide: Glide::Always,
                ..base
            },
            &[
                (GlideTime, 1.16),
                (Attack, 4.1),
                (Release, 8.3),
                (LfoFilter, 1.45),
                (Reverb, 0.83),
                (Shimmer, 0.64),
                (Size, 0.99),
            ],
        ),
        with(
            "Void Transmission",
            "Textura de radio con fase móvil y pulsación irregular al mezclar notas.",
            Patch {
                wave_a: Square,
                wave_b: Pink,
                filter: Filter::Band,
                ..base
            },
            &[
                (OscMix, 0.47),
                (Cutoff, 1350.0),
                (Resonance, 0.9),
                (LfoRate, 0.42),
                (LfoAmp, 0.71),
                (Phaser, 0.88),
                (Drive, 0.22),
            ],
        ),
        with(
            "Lost Memories",
            "Teclas desgastadas con desviación lenta y un eco amortiguado.",
            Patch {
                wave_a: Triangle,
                wave_b: Sine,
                ..base
            },
            &[
                (Attack, 0.028),
                (Decay, 0.95),
                (Sustain, 0.29),
                (Drift, 0.29),
                (LfoPitch, 0.13),
                (Chorus, 0.55),
                (OutCutoff, 2600.0),
                (Delay, 0.31),
            ],
        ),
        with(
            "Nebula Choir",
            "Nube vocal grave con cuatro voces y brillo amplio.",
            Patch {
                wave_a: Triangle,
                wave_b: Saw,
                unison: 4,
                filter: Filter::Band,
                ..base
            },
            &[
                (Detune, 17.0),
                (Spread, 0.93),
                (Cutoff, 1050.0),
                (Resonance, 0.75),
                (Attack, 2.9),
                (Release, 6.8),
                (LfoPan, 0.56),
                (Shimmer, 0.23),
            ],
        ),
        with(
            "Submerged",
            "Burbujeo FM filtrado, con modulación de profundidad y eco oscuro.",
            Patch {
                wave_a: Sine,
                wave_b: Pink,
                ..base
            },
            &[
                (Fm, 1.65),
                (FmRatio, 1.34),
                (OscMix, 0.27),
                (Cutoff, 640.0),
                (Resonance, 0.74),
                (LfoRate, 0.23),
                (LfoFilter, 1.8),
                (OutCutoff, 1960.0),
            ],
        ),
        with(
            "Beyond Time",
            "Solista con portamento de varios segundos y resplandor ascendente.",
            Patch {
                wave_a: Sine,
                wave_b: Triangle,
                mono: true,
                glide: Glide::Always,
                linear: true,
                ..base
            },
            &[
                (GlideTime, 3.5),
                (Attack, 0.77),
                (Fm, 0.57),
                (FmRatio, 1.01),
                (Reverb, 0.79),
                (Release, 8.8),
                (Shimmer, 0.39),
                (Delay, 0.28),
            ],
        ),
    ]
}
