use std::f64::consts::FRAC_PI_2;

const SIZE: usize = 2048;
const QUARTER: usize = SIZE / 4;
const SINE: [f32; SIZE] = sine_table();

const fn sine_table() -> [f32; SIZE] {
    let mut values = [0.0; SIZE];
    let mut i = 0;
    while i < SIZE {
        let positive = i % (SIZE / 2);
        let reflected = if positive > QUARTER {
            SIZE / 2 - positive
        } else {
            positive
        };
        let x = reflected as f64 * FRAC_PI_2 / QUARTER as f64;
        let x2 = x * x;
        let y = x
            * (1.0
                + x2 * (-1.0 / 6.0
                    + x2 * (1.0 / 120.0
                        + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))));
        values[i] = if i < SIZE / 2 { y as f32 } else { -y as f32 };
        i += 1;
    }
    values
}

/// Linear interpolation over a cycle. Phase is non-negative and may exceed one cycle.
#[inline]
pub(crate) fn sine(phase: f32) -> f32 {
    let position = phase * SIZE as f32;
    let index = position as usize;
    let frac = position - index as f32;
    let a = SINE[index & (SIZE - 1)];
    let b = SINE[(index + 1) & (SIZE - 1)];
    a + (b - a) * frac
}
