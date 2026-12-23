use serde::Serialize;
use stintlab_core::{Lap, Sample};

/// Vitesse d'amortisseur qui sépare les réglages lents des rapides, en m/s.
/// C'est une valeur courante : chaque voiture a la sienne.
const FAST: f32 = 0.05;
/// En dessous, en mètres, le jeu n'a pas donné de vrai débattement.
const STILL: f32 = 0.0005;

#[derive(Debug, Clone, Serialize)]
pub struct Suspension {
    /// Dans l'ordre AVG, AVD, ARG, ARD.
    pub wheels: Vec<WheelTravel>,
    /// Hauteur de caisse la plus basse, avant et arrière, en mm.
    pub lowest: [f32; 2],
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct WheelTravel {
    /// Débattement utilisé entre le plus détendu et le plus comprimé, en mm.
    pub used: f32,
    /// Part du temps passée dans chaque plage de l'amortisseur, de 0 à 1.
    pub fast_rebound: f32,
    pub slow_rebound: f32,
    pub slow_bump: f32,
    pub fast_bump: f32,
}

type Read = fn(&Sample) -> f32;

/// Rend `None` si le débattement n'est pas mesuré.
pub fn suspension(laps: &[&Lap]) -> Option<Suspension> {
    let wheels: [(Read, Read); 4] = [
        (|s| s.travel_fl, |s| s.load_fl),
        (|s| s.travel_fr, |s| s.load_fr),
        (|s| s.travel_rl, |s| s.load_rl),
        (|s| s.travel_rr, |s| s.load_rr),
    ];
    let all = || laps.iter().flat_map(|l| &l.samples);
    let lowest =
        |height: fn(&Sample) -> f32| all().map(height).fold(f32::INFINITY, f32::min) * 1_000.0;
    Some(Suspension {
        wheels: wheels
            .into_iter()
            .map(|(travel, load)| wheel(laps, travel, load))
            .collect::<Option<_>>()?,
        lowest: [lowest(|s| s.ride_front), lowest(|s| s.ride_rear)],
    })
}

fn wheel(
    laps: &[&Lap],
    travel: fn(&Sample) -> f32,
    load: fn(&Sample) -> f32,
) -> Option<WheelTravel> {
    let all = || laps.iter().flat_map(|l| &l.samples);
    let (low, high) = all()
        .map(travel)
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), t| {
            (a.min(t), b.max(t))
        });
    // Sans aucun point, les deux bornes sont infinies.
    if high - low < STILL {
        return None;
    }

    // Une roue plus chargée est plus comprimée : cela donne le sens de la mesure.
    let count = all().count() as f32;
    let mean = |f: fn(&Sample) -> f32| all().map(f).sum::<f32>() / count;
    let (mid_travel, mid_load) = (mean(travel), mean(load));
    let together: f32 = all()
        .map(|s| (travel(s) - mid_travel) * (load(s) - mid_load))
        .sum();
    let bump = if together < 0.0 { -1.0 } else { 1.0 };

    let (mut time, mut total) = ([0.0f32; 4], 0.0);
    for pair in laps.iter().flat_map(|l| l.samples.windows(2)) {
        let dt = (pair[1].time_ms - pair[0].time_ms) / 1_000.0;
        // Un trou dans les mesures fausserait la vitesse.
        if !(dt > 0.0 && dt < 0.1) {
            continue;
        }
        let speed = bump * (travel(&pair[1]) - travel(&pair[0])) / dt;
        let range = match speed {
            v if v < -FAST => 0,
            v if v < 0.0 => 1,
            v if v <= FAST => 2,
            _ => 3,
        };
        time[range] += dt;
        total += dt;
    }
    let share = |i: usize| if total > 0.0 { time[i] / total } else { 0.0 };
    Some(WheelTravel {
        used: (high - low) * 1_000.0,
        fast_rebound: share(0),
        slow_rebound: share(1),
        slow_bump: share(2),
        fast_bump: share(3),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;
    use stintlab_core::LapStatus;

    /// La roue avant gauche oscille de 20 mm, comprimée quand elle est chargée.
    fn lap(sign: f32, period_ms: f32) -> Lap {
        let samples = (0..2_000)
            .map(|i| {
                let time_ms = i as f32 * 10.0;
                let wave = (time_ms / period_ms * TAU).sin();
                let travel = 0.05 + 0.01 * wave * sign;
                Sample {
                    time_ms,
                    travel_fl: travel,
                    travel_fr: travel,
                    travel_rl: travel,
                    travel_rr: travel,
                    load_fl: 3_000.0 + 1_000.0 * wave,
                    load_fr: 3_000.0 + 1_000.0 * wave,
                    load_rl: 3_000.0 + 1_000.0 * wave,
                    load_rr: 3_000.0 + 1_000.0 * wave,
                    ride_front: 0.06 - 0.01 * wave,
                    ride_rear: 0.07,
                    ..Default::default()
                }
            })
            .collect();
        Lap {
            number: 1,
            time_ms: 20_000,
            sectors: vec![],
            status: LapStatus::Valid,
            air_temp: 0.0,
            road_temp: 0.0,
            samples,
        }
    }

    #[test]
    fn mesure_la_course_et_les_vitesses() {
        let slow = suspension(&[&lap(1.0, 2_000.0)]).unwrap();
        assert!((slow.wheels[0].used - 20.0).abs() < 0.1);
        assert!((slow.lowest[0] - 50.0).abs() < 0.1 && (slow.lowest[1] - 70.0).abs() < 0.1);
        assert!(slow.wheels[0].fast_bump == 0.0 && slow.wheels[0].slow_bump > 0.45);
        let quick = suspension(&[&lap(1.0, 200.0)]).unwrap();
        assert!(
            quick.wheels[0].fast_bump > 0.35 && quick.wheels[0].fast_rebound > 0.35,
            "{quick:?}"
        );
    }

    #[test]
    fn retrouve_le_sens_de_la_compression() {
        // Montée lente et descente rapide : la compression est la partie lente.
        let mut a = lap(1.0, 2_000.0);
        for (i, s) in a.samples.iter_mut().enumerate() {
            let t = (i % 100) as f32;
            let wave = if t < 90.0 {
                t / 90.0
            } else {
                (100.0 - t) / 10.0
            };
            s.travel_fl = -0.02 * wave;
            s.load_fl = 1_000.0 * wave;
        }
        let w = suspension(&[&a]).unwrap().wheels[0];
        assert!(w.slow_bump > 0.85 && w.fast_rebound > 0.08, "{w:?}");
    }

    #[test]
    fn ne_dit_rien_sans_mesure() {
        assert!(suspension(&[&lap(0.0, 200.0)]).is_none());
        assert!(suspension(&[]).is_none());
    }
}
