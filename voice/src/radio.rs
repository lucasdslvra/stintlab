//! L'effet radio : la voix de l'ingénieur comme dans un casque de course.

use crate::Clip;
use std::f32::consts::{FRAC_1_SQRT_2, TAU};

/// Bande passante d'une radio de stand, en Hz.
const LOW: f32 = 350.0;
const HIGH: f32 = 3_200.0;
/// Le compresseur écrase ce qui dépasse, pour rester audible sur le moteur.
const THRESHOLD: f32 = 0.1;
const RATIO: f32 = 6.0;
const ATTACK: f32 = 0.020;
const RELEASE: f32 = 0.250;

pub fn radio(mut clip: Clip) -> Clip {
    let rate = clip.rate as f32;
    let mut low = Filter::high_pass(LOW, rate);
    let mut high = Filter::low_pass(HIGH, rate);
    let coef = |time: f32| 1.0 - (-1.0 / (time * rate)).exp();
    let (attack, release) = (coef(ATTACK), coef(RELEASE));
    let mut level = 0.0_f32;
    for s in &mut clip.samples {
        let x = high.run(low.run(*s));
        let speed = if x.abs() > level { attack } else { release };
        level += speed * (x.abs() - level);
        *s = x * (level / THRESHOLD).max(1.0).powf(1.0 / RATIO - 1.0);
    }
    clip.level()
}

/// Filtre du second ordre (formules de Robert Bristow-Johnson).
struct Filter {
    b: [f32; 3],
    a: [f32; 2],
    x: [f32; 2],
    y: [f32; 2],
}

impl Filter {
    fn low_pass(freq: f32, rate: f32) -> Self {
        Filter::new(freq, rate, |cos| (1.0 - cos) / 2.0, 1.0)
    }

    fn high_pass(freq: f32, rate: f32) -> Self {
        Filter::new(freq, rate, |cos| (1.0 + cos) / 2.0, -1.0)
    }

    fn new(freq: f32, rate: f32, side: impl Fn(f32) -> f32, sign: f32) -> Self {
        // Au-delà de la moitié de l'échantillonnage, le filtre serait instable.
        let (sin, cos) = (TAU * freq.min(rate * 0.45) / rate).sin_cos();
        let alpha = sin * FRAC_1_SQRT_2;
        let a0 = 1.0 + alpha;
        let b = side(cos) / a0;
        Filter {
            b: [b, 2.0 * sign * b, b],
            a: [-2.0 * cos / a0, (1.0 - alpha) / a0],
            x: [0.0; 2],
            y: [0.0; 2],
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1]
            - self.a[0] * self.y[0]
            - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ce qui reste d'un son pur mêlé à une voix à 1 000 Hz.
    fn kept(freq: f32) -> f32 {
        let rate = 44_100.0;
        let mut f = [Filter::high_pass(LOW, rate), Filter::low_pass(HIGH, rate)];
        (0..44_100)
            .map(|i| (TAU * freq * i as f32 / rate).sin())
            .map(|x| f.iter_mut().fold(x, |x, f| f.run(x)))
            .skip(4_410)
            .fold(0.0, |m: f32, y| m.max(y.abs()))
    }

    #[test]
    fn garde_la_voix_et_coupe_le_reste() {
        assert!(kept(1_000.0) > 0.9);
        assert!(kept(80.0) < 0.1);
        assert!(kept(12_000.0) < 0.1);
    }

    #[test]
    fn rapproche_les_passages_faibles_et_forts() {
        let tone =
            |amp: f32| (0..22_050).map(move |i| amp * (TAU * 1_000.0 * i as f32 / 44_100.0).sin());
        let clip = Clip {
            rate: 44_100,
            samples: tone(0.05).chain(tone(0.8)).collect(),
        };
        let out = radio(clip).samples;
        let peak = |s: &[f32]| s.iter().fold(0.0_f32, |m, y| m.max(y.abs()));
        let gap = peak(&out[30_000..]) / peak(&out[10_000..20_000]);
        assert!(gap < 5.0, "16 fois plus fort au départ, {gap} après");
        assert!(peak(&out) <= 0.9001);
    }
}
