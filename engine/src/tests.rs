use super::*;
use std::f32::consts::PI;
use stintlab_core::Sample;

/// Un circuit en forme de stade : deux lignes droites de 400 m et deux
/// demi-tours à droite de 60 m de rayon, départ au milieu d'une ligne droite.
const STRAIGHT: f32 = 400.0;
const RADIUS: f32 = 60.0;

fn at(d: f32) -> (f32, f32, f32) {
    let arc = PI * RADIUS;
    let d = d.rem_euclid(2.0 * (STRAIGHT + arc));
    let half = STRAIGHT / 2.0;
    // (x, z, courbure), z vers le bas
    if d < half {
        (d, 0.0, 0.0)
    } else if d < half + arc {
        let a = (d - half) / RADIUS;
        (
            half + RADIUS * a.sin(),
            RADIUS * (1.0 - a.cos()),
            1.0 / RADIUS,
        )
    } else if d < half + arc + STRAIGHT {
        (half - (d - half - arc), 2.0 * RADIUS, 0.0)
    } else if d < half + 2.0 * arc + STRAIGHT {
        let a = (d - half - arc - STRAIGHT) / RADIUS;
        (
            -half - RADIUS * a.sin(),
            RADIUS * (1.0 + a.cos()),
            1.0 / RADIUS,
        )
    } else {
        (d - 2.0 * (STRAIGHT + arc), 0.0, 0.0)
    }
}

/// Un tour où la voiture tourne parfaitement, sauf ce que change `tweak`.
fn lap(number: u32, seconds: f32, tweak: impl Fn(&mut Sample)) -> Lap {
    let length = 2.0 * (STRAIGHT + PI * RADIUS);
    let count = 4_000;
    let samples = (0..count)
        .map(|i| {
            let pos = i as f32 / count as f32;
            let d = pos * length;
            let (x, z, _) = at(d);
            // Entrée et sortie de virage progressives, comme en vrai.
            let curve = (-10..=10).map(|k| at(d + k as f32 * 3.0).2).sum::<f32>() / 21.0;
            let speed = 160.0 - 70.0 * curve * RADIUS;
            let v = speed / 3.6;
            let mut s = Sample {
                time_ms: pos * seconds * 1_000.0,
                pos,
                x,
                z,
                speed,
                steer: curve * 12.0,
                yaw_rate: v * curve,
                g_lat: v * v * curve / 9.81,
                brake: if at(d).2 == 0.0 && at(d + 80.0).2 > 0.0 {
                    0.8
                } else {
                    0.0
                },
                ..Default::default()
            };
            tweak(&mut s);
            s
        })
        .collect();
    Lap {
        number,
        time_ms: (seconds * 1_000.0) as i32,
        sectors: vec![],
        status: LapStatus::Valid,
        air_temp: 20.0,
        road_temp: 25.0,
        samples,
    }
}

fn run(laps: &[Lap]) -> Analysis {
    analyse(laps.iter().map(|l| (l, l.status)), &[]).unwrap()
}

fn first_corner(s: &Sample) -> bool {
    s.pos < 0.5 && s.yaw_rate.abs() > 0.35
}

#[test]
fn trouve_les_deux_virages_et_leurs_phases() {
    let sections = [Section {
        name: "Parabolique".into(),
        start: 0.6,
        end: 0.85,
    }];
    let laps = [lap(1, 40.0, |_| {})];
    let a = analyse(laps.iter().map(|l| (l, l.status)), &sections).unwrap();
    assert!(
        (a.length - 2.0 * (STRAIGHT + PI * RADIUS)).abs() < 5.0,
        "{}",
        a.length
    );
    assert_eq!(a.corners.len(), 2);
    let c = &a.corners[1];
    assert_eq!((c.corner.number, c.corner.side), (2, Side::Right));
    assert_eq!(c.corner.name.as_deref(), Some("Parabolique"));
    assert_eq!(a.corners[0].corner.name, None);
    let phases: Vec<_> = c.phases.iter().map(|p| p.phase).collect();
    assert_eq!(
        phases,
        [Phase::Braking, Phase::Entry, Phase::Middle, Phase::Exit]
    );
    assert!(c.phases.windows(2).all(|p| p[0].end == p[1].start));
    let braking = (c.phases[0].end - c.phases[0].start) * a.length;
    assert!((50.0..90.0).contains(&braking), "{braking} m");
}

#[test]
fn une_voiture_neutre_n_a_pas_de_defaut() {
    let a = run(&[
        lap(1, 40.0, |_| {}),
        lap(2, 40.1, |_| {}),
        lap(3, 40.2, |_| {}),
    ]);
    assert!(a.balance_known);
    assert!(a.corners.iter().all(|c| c.defect.is_none()));
}

#[test]
fn mesure_le_sous_virage_quelle_que_soit_l_unite_du_volant() {
    for unit in [1.0, -57.3, 0.01] {
        let laps: Vec<Lap> = (1..=5)
            .map(|n| {
                lap(n, 40.0 + n as f32 / 10.0, |s| {
                    s.steer *= if first_corner(s) { 1.25 * unit } else { unit };
                })
            })
            .collect();
        let a = run(&laps);
        let d = a.corners[0].defect.expect("un défaut");
        assert_eq!((d.behaviour, d.laps), (Behaviour::Understeer, 5));
        assert_eq!((d.origin, d.confidence), (Origin::Setup, Confidence::High));
        assert!((d.excess - 0.25).abs() < 0.05, "{}", d.excess);
        assert_eq!(a.corners[1].defect, None);
    }
}

#[test]
fn distingue_le_pilote_de_la_voiture() {
    let slide = |s: &mut Sample| {
        if first_corner(s) {
            s.steer *= 0.5
        }
    };
    let laps = [
        lap(1, 40.0, slide),
        lap(2, 40.1, |_| {}),
        lap(3, 40.2, |_| {}),
        lap(4, 40.3, |_| {}),
    ];
    let d = run(&laps).corners[0].defect.unwrap();
    assert_eq!(
        (d.behaviour, d.origin),
        (Behaviour::Oversteer, Origin::Driver)
    );
    assert_eq!(
        run(&laps[..2]).corners[0].defect.unwrap().origin,
        Origin::Unknown
    );
}

#[test]
fn calcule_le_temps_perdu_par_virage() {
    // Le second tour perd 0,3 s, seulement dans le premier virage.
    let slow = |s: &mut Sample| s.time_ms += 300.0 * ((s.pos - 0.2) / 0.1).clamp(0.0, 1.0);
    let mut b = lap(2, 40.0, slow);
    b.time_ms += 300;
    let a = run(&[lap(1, 40.0, |_| {}), b]);
    let loss: Vec<f32> = a.corners.iter().map(|c| c.passes[1].loss_ms).collect();
    assert!(
        (loss[0] - 300.0).abs() < 5.0 && loss[1].abs() < 5.0,
        "{loss:?}"
    );
    assert!((a.corners[0].loss_ms - 150.0).abs() < 5.0);
}

#[test]
fn accepte_un_virage_sur_la_ligne() {
    let shift = |s: &mut Sample| {
        let d = (s.pos + 0.25) * 2.0 * (STRAIGHT + PI * RADIUS);
        let (x, z, curve) = at(d);
        *s = Sample {
            x,
            z,
            speed: 160.0 - 4_200.0 * curve,
            ..*s
        };
    };
    let a = run(&[lap(1, 40.0, shift)]);
    assert_eq!(a.corners.len(), 2);
    assert!(a
        .corners
        .iter()
        .all(|c| c.passes[0].time_ms > 0.0 && c.passes[0].time_ms < 20_000.0));
}

#[test]
fn ignore_les_tours_ecartes_ou_troues() {
    assert!(analyse([(&lap(1, 40.0, |_| {}), LapStatus::OffTrack)], &[]).is_none());
    let mut holes = lap(1, 40.0, |_| {});
    holes.samples.truncate(1_000);
    assert!(analyse([(&holes, LapStatus::Valid)], &[]).is_none());
}

#[test]
fn sans_volant_exploitable_l_equilibre_est_inconnu() {
    let a = run(&[lap(1, 40.0, |s| s.steer = 0.0)]);
    assert!(!a.balance_known);
    assert!(a.balance.iter().all(|r| r.excess.is_none()));
}
