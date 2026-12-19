use aether_engine::diagnostics::polyphony_project;
use aether_engine::model::Command;
use aether_engine::Engine;
use std::time::Instant;

fn main() {
    let seconds = std::env::args()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .unwrap_or(180_u32)
        .clamp(10, 3600);
    let rate = 48_000;
    let init = Instant::now();
    let mut engine = Engine::new(rate, &polyphony_project());
    let init_ms = init.elapsed().as_secs_f64() * 1000.0;
    engine.command(Command::Play { enabled: true });
    let start = Instant::now();
    let mut worst = 0.0_f64;
    let mut overruns = 0_u64;
    let mut max = 0.0_f32;
    let mut voices = 0;
    let block = 256;
    for _ in 0..(u64::from(rate) * u64::from(seconds)).div_ceil(block) {
        let start_block = Instant::now();
        for _ in 0..block {
            for sample in engine.sample([0.0; 2]) {
                assert!(sample.is_finite() && sample.abs() <= 0.960_001);
                max = max.max(sample.abs());
            }
        }
        engine.block_ended();
        let elapsed = start_block.elapsed().as_secs_f64() * 1000.0;
        voices = voices.max(engine.active_voice_count());
        worst = worst.max(elapsed);
        if elapsed > 1000.0 * block as f64 / f64::from(rate) {
            overruns += 1;
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    println!("audio_s={seconds} wall_s={elapsed:.3} init_ms={init_ms:.2} offline_cpu={:.2}% worst_block_ms={worst:.3} over_budget={overruns} peak={max:.5} max_voices={voices}",
        elapsed * 100.0 / f64::from(seconds));
}
