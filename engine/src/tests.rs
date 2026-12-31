use super::*;
use std::collections::HashMap;
use std::f32::consts::PI;
use stintlab_core::setup::{Axle, IdealPressure, Kind, Range, Setting, Setup};
use stintlab_core::{Feeling, Sample, Section};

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
        weather: Default::default(),
        samples,
    }
}

fn run(laps: &[Lap]) -> Analysis {
    analyse(laps.iter().map(|l| (l, l.status)), &TrackMap::default()).unwrap()
}

fn first_corner(s: &Sample) -> bool {
    s.pos < 0.5 && s.yaw_rate.abs() > 0.35
}

#[test]
fn trouve_les_deux_virages_et_leurs_phases() {
    let track = TrackMap {
        sections: vec![Section {
            name: "Parabolique".into(),
            start: 0.6,
            end: 0.85,
        }],
        ..Default::default()
    };
    let laps = [lap(1, 40.0, |_| {})];
    let a = analyse(laps.iter().map(|l| (l, l.status)), &track).unwrap();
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
    assert!(analyse(
        [(&lap(1, 40.0, |_| {}), LapStatus::OffTrack)],
        &TrackMap::default()
    )
    .is_none());
    let mut holes = lap(1, 40.0, |_| {});
    holes.samples.truncate(1_000);
    assert!(analyse([(&holes, LapStatus::Valid)], &TrackMap::default()).is_none());
}

#[test]
fn montre_les_tours_ecartes_sans_les_compter() {
    let mut wide = lap(2, 38.0, |s| {
        let off = (0.30..0.32).contains(&s.pos) || (0.322..0.33).contains(&s.pos);
        s.tyres_out = if off || s.pos > 0.8 && s.pos < 0.81 {
            3.0
        } else {
            2.0
        };
        s.speed *= 1.5;
    });
    let mut holes = lap(3, 40.0, |_| {});
    holes.samples.truncate(1_000);
    (wide.status, holes.status) = (LapStatus::OffTrack, LapStatus::Partial);
    let laps = [lap(1, 40.0, |_| {}), wide, holes, lap(4, 40.2, |_| {})];
    let mut all = run(&laps);
    let alone = run(&[laps[0].clone(), laps[3].clone()]);
    assert_eq!(all.others.len(), 1);
    let other = &all.others[0];
    assert_eq!((other.trace.number, other.status), (2, LapStatus::OffTrack));
    assert_eq!(other.trace.speed.len(), all.path.len());
    let off = &other.trace.off;
    assert_eq!(
        off.len(),
        2,
        "un bref retour en piste ne coupe pas la sortie"
    );
    assert!((off[0].from - 0.30).abs() < 0.001 && (off[0].to - 0.33).abs() < 0.001);
    assert!(all.laps.iter().all(|l| l.off.is_empty()));

    // Tout le reste est identique à une analyse sans ce tour.
    all.others.clear();
    assert_eq!(format!("{all:?}"), format!("{alone:?}"));
}

#[test]
fn sans_volant_exploitable_l_equilibre_est_inconnu() {
    let a = run(&[lap(1, 40.0, |s| s.steer = 0.0)]);
    assert!(!a.balance_known);
    assert!(a.balance.iter().all(|r| r.excess.is_none()));
}

fn setting(id: &str, kind: Kind, axle: Option<Axle>, value: i32, min: i32, max: i32) -> Setting {
    Setting {
        id: id.into(),
        kind,
        axle,
        side: None,
        label: None,
        value,
        range: Some(Range { min, max, step: 1 }),
        scale: None,
        clicks: true,
        choices: vec![],
    }
}

fn setup(front_bar: i32) -> Setup {
    let (front, rear) = (Some(Axle::Front), Some(Axle::Rear));
    Setup {
        settings: vec![
            setting("ARB_FRONT", Kind::AntiRoll, front, front_bar, 0, 10),
            setting("ARB_REAR", Kind::AntiRoll, rear, 3, 0, 10),
            setting("PRESSURE_LF", Kind::Pressure, front, 23, 15, 35),
            setting("PRESSURE_RF", Kind::Pressure, front, 24, 15, 35),
            setting("PRESSURE_LR", Kind::Pressure, rear, 23, 15, 35),
            setting("BRAKE_POWER_MULT", Kind::BrakePower, None, 100, 70, 100),
        ],
        locked: Vec::new(),
        limits_known: true,
        ideal_pressure: Some(IdealPressure {
            front: 27.0,
            rear: 27.0,
        }),
    }
}

/// Un stint qui sous-vire au premier virage, pneus avant trop gonflés.
fn understeer(pressure: f32) -> Analysis {
    let laps: Vec<Lap> = (1..=5)
        .map(|n| {
            lap(n, 40.0 + n as f32 / 10.0, |s| {
                if first_corner(s) {
                    s.steer *= 1.25;
                }
                (s.pressure_fl, s.pressure_fr) = (pressure, pressure);
                (s.pressure_rl, s.pressure_rr) = (27.2, 27.2);
            })
        })
        .collect();
    run(&laps)
}

fn moves(advice: &[Advice]) -> Vec<(Kind, Option<Axle>, bool)> {
    advice
        .iter()
        .map(|a| (a.step.kind, a.step.axle, a.step.up))
        .collect()
}

#[test]
fn conseille_d_abord_ce_qui_vise_le_defaut() {
    let (front, rear) = (Some(Axle::Front), Some(Axle::Rear));
    let none = HashMap::new();
    let a = understeer(29.2);
    let advice = advise(&a, &none, &setup(5), &[]);
    let found = moves(&advice);
    assert!(
        found[..2].contains(&(Kind::AntiRoll, front, false)),
        "{found:?}"
    );
    assert!(
        found[..2].contains(&(Kind::Pressure, front, false)),
        "{found:?}"
    );
    assert!(!found.iter().any(|m| m.0 == Kind::Pressure && m.1 == rear));

    let bar = advice
        .iter()
        .find(|a| a.step.kind == Kind::AntiRoll)
        .unwrap();
    assert_eq!((bar.changes[0].from, bar.changes[0].to), (5, 4));
    assert_eq!(bar.corners, [1]);
    // 2,2 psi de trop à chaud : 2 de moins à froid, des deux côtés.
    let tyres = advice
        .iter()
        .find(|a| a.step.kind == Kind::Pressure)
        .unwrap();
    let to: Vec<i32> = tyres.changes.iter().map(|c| c.to).collect();
    assert_eq!(to, [21, 22]);

    // Barre déjà au minimum : le conseil disparaît.
    let found = moves(&advise(&a, &none, &setup(0), &[]));
    assert!(!found.contains(&(Kind::AntiRoll, front, false)));
    // Déjà essayé : il passe derrière les autres.
    let last = advise(&a, &none, &setup(5), &[bar.step]);
    assert!(last.last().unwrap().tried && last.last().unwrap().step == bar.step);
}

#[test]
fn le_ressenti_confirme_nuance_ou_complete() {
    let a = understeer(27.0);
    let bar = |feelings: &[(u32, Feeling)]| {
        advise(&a, &feelings.iter().copied().collect(), &setup(5), &[])
            .into_iter()
            .find(|a| a.step.axle == Some(Axle::Front))
            .map(|a| a.score)
            .unwrap()
    };
    let alone = bar(&[]);
    assert!(bar(&[(1, Feeling::FrontSlides)]) > alone);
    assert!(bar(&[(1, Feeling::RearSlides)]) < alone);

    let locks = HashMap::from([(2, Feeling::LocksUp)]);
    let found = advise(&a, &locks, &setup(5), &[]);
    let brakes = found
        .iter()
        .find(|a| a.step.kind == Kind::BrakePower)
        .unwrap();
    assert_eq!(
        (brakes.corners.as_slice(), brakes.changes[0].to),
        (&[2][..], 98)
    );
}

#[test]
fn compare_deux_stints_virage_par_virage() {
    // Le second stint gagne 0,4 s, seulement dans le premier virage.
    let quick = |s: &mut Sample| s.time_ms -= 400.0 * ((s.pos - 0.2) / 0.1).clamp(0.0, 1.0);
    let before = [lap(1, 40.0, |_| {}), lap(2, 40.0, |_| {})];
    let mut after = [lap(1, 40.0, quick), lap(2, 40.0, quick)];
    after.iter_mut().for_each(|l| l.time_ms -= 400);
    fn pairs(laps: &[Lap]) -> impl Iterator<Item = (&Lap, LapStatus)> {
        laps.iter().map(|l| (l, l.status))
    }
    let c = compare(pairs(&before), pairs(&after), &TrackMap::default()).unwrap();
    assert_eq!(c.before.path.len(), c.after.path.len());
    let gain: Vec<f32> = c
        .before
        .corners
        .iter()
        .zip(&c.after.corners)
        .map(|(b, a)| b.passes[0].time_ms - a.passes[0].time_ms)
        .collect();
    assert!(
        (gain[0] - 400.0).abs() < 5.0 && gain[1].abs() < 5.0,
        "{gain:?}"
    );
    assert!(compare(pairs(&before), [], &TrackMap::default()).is_none());
}

#[test]
fn mesure_le_freinage_et_la_remise_des_gaz() {
    // Le second tour freine 20 m plus tôt que le premier.
    let brake = |from: f32| {
        move |s: &mut Sample| {
            let d = s.pos * 2.0 * (STRAIGHT + PI * RADIUS);
            let first = STRAIGHT / 2.0;
            s.brake = if (first - from..first).contains(&d) {
                0.9
            } else {
                0.0
            };
            s.gas = if s.pos > 0.27 { 1.0 } else { 0.0 };
        }
    };
    let a = run(&[lap(1, 40.0, brake(80.0)), lap(2, 40.1, brake(100.0))]);
    let passes = &a.corners[0].passes;
    let (one, two) = (passes[0].brake_m.unwrap(), passes[1].brake_m.unwrap());
    assert!((two - one - 20.0).abs() < 5.0, "{one} {two}");
    assert!(passes[0].throttle_m.unwrap() > 1.0);
    assert_eq!(a.corners[1].passes[0].brake_m, None);
}

/// Rotation des roues sans glissement, avec un rayon de 0,33 m.
fn rolling(s: &mut Sample) {
    let spin = s.speed / 3.6 / 0.33;
    (s.spin_fl, s.spin_fr, s.spin_rl, s.spin_rr) = (spin, spin, spin, spin);
}

#[test]
fn compte_les_roues_bloquees() {
    let laps: Vec<Lap> = (1..=4)
        .map(|n| {
            lap(n, 40.0, |s| {
                rolling(s);
                if n > 1 && s.brake > 0.0 && s.pos < 0.5 {
                    s.spin_fr *= 0.4;
                }
            })
        })
        .collect();
    let a = run(&laps);
    let slips = &a.corners[0].slips;
    assert_eq!(slips.len(), 1, "{slips:?}");
    assert_eq!(
        (slips[0].kind, slips[0].axle, slips[0].laps),
        (SlipKind::Lock, Axle::Front, 3)
    );
    assert!(a.corners[1].slips.is_empty());
    let advice = advise(&a, &HashMap::new(), &setup(5), &[]);
    let brakes = advice
        .iter()
        .find(|a| a.step.kind == Kind::BrakePower)
        .unwrap();
    assert_eq!(brakes.corners, [1]);
    // Sans mesure des roues, on ne dit rien.
    assert!(run(&[lap(1, 40.0, |_| {})]).corners[0].slips.is_empty());
}

#[test]
fn assemble_le_tour_ideal() {
    let gain = |s: &mut Sample| s.time_ms -= 300.0 * ((s.pos - 0.2) / 0.1).clamp(0.0, 1.0);
    let mut a = lap(1, 40.0, |_| {});
    a.sectors = vec![20_000, 20_000];
    let mut b = lap(2, 40.4, gain);
    b.sectors = vec![19_900, 20_200];
    b.time_ms = 40_100;
    let found = run(&[a.clone(), b]).ideal.unwrap();
    assert_eq!((found.time_ms, found.gain_ms), (39_900, 100));
    assert_eq!((found.sectors[0].lap, found.sectors[1].lap), (2, 1));
    assert_eq!(found.sectors[0].corners, [1]);
    assert!(found.sectors[1].corners.is_empty());
    assert!(run(&[a]).ideal.is_none());
}

#[test]
fn juge_l_etagement_de_la_boite() {
    let shift = |lower: f32, top: f32| {
        move |s: &mut Sample| {
            // Deux rapports : la quatrième, puis la cinquième en ligne droite.
            s.gas = 1.0;
            s.gear = if s.speed > 140.0 { 5.0 } else { 4.0 };
            s.rpm = if s.gear == 5.0 { top } else { lower };
        }
    };
    let judge = |lower, top| {
        let l = lap(1, 40.0, shift(lower, top));
        gearing([(&l, LapStatus::Valid)], 8_000).unwrap()
    };
    assert_eq!(judge(7_900.0, 8_000.0).top, Some(TopGear::TooShort));
    assert_eq!(judge(7_900.0, 7_700.0).top, Some(TopGear::Fine));
    // Aucun rapport n'approche le régime annoncé : il est sans doute faux.
    assert_eq!(judge(7_000.0, 7_000.0).top, None);
    let long = judge(7_900.0, 7_000.0);
    assert_eq!(long.top, Some(TopGear::TooLong));
    assert_eq!(long.gears[0].next_rpm, Some(7_000));
    assert_eq!((long.gears[1].gear, long.gears[1].next_rpm), (5, None));
    assert!(gearing([(&lap(1, 40.0, |_| {}), LapStatus::Valid)], 0).is_none());
}

#[test]
fn la_confiance_suit_la_regularite_et_le_ressenti() {
    let first = |a: &Analysis, feelings: &HashMap<u32, Feeling>| {
        advise(a, feelings, &setup(5), &[])
            .into_iter()
            .find(|a| a.step.kind == Kind::AntiRoll)
            .unwrap()
            .confidence
    };
    let (none, no) = (HashMap::new(), HashMap::from([(1, Feeling::RearSlides)]));
    let mut a = understeer(27.0);
    assert_eq!(first(&a, &none), Confidence::High);
    assert_eq!(first(&a, &no), Confidence::Medium);
    a.laps[4].time_ms += 1_000;
    assert_eq!(first(&a, &none), Confidence::Medium);
}

#[test]
fn repere_une_voiture_qui_talonne() {
    let (front, rear) = (Some(Axle::Front), Some(Axle::Rear));
    let normal = |s: &mut Sample| {
        (s.ride_front, s.ride_rear) = (0.05, 0.06);
        (s.travel_fl, s.travel_fr, s.travel_rl, s.travel_rr) = (0.04, 0.04, 0.05, 0.05);
        (s.stop_fl, s.stop_fr, s.stop_rl, s.stop_rr) = (0.1, 0.1, 0.1, 0.1);
    };
    let stint = |count: u32, tweak: &dyn Fn(u32, &mut Sample)| -> Vec<Lap> {
        (1..=count)
            .map(|n| {
                lap(n, 40.0, |s| {
                    normal(s);
                    tweak(n, s);
                })
            })
            .collect()
    };
    let car = Setup {
        settings: vec![
            setting("ROD_LENGTH_LF", Kind::RideHeight, front, 8, 0, 20),
            setting("SPRING_RATE_LR", Kind::Spring, rear, 8, 0, 20),
        ],
        ..setup(5)
    };
    let tips = |a: &Analysis| moves(&advise(a, &HashMap::new(), &car, &[]));

    let a = run(&stint(4, &|_, _| {}));
    assert!(a.contacts.floor_known && a.contacts.stop_known);
    assert!(a.contacts.found.is_empty() && tips(&a).is_empty());

    // Le châssis frotte au premier virage, l'arrière est en butée en ligne droite.
    let a = run(&stint(4, &|_, s| {
        if first_corner(s) {
            s.ride_front = 0.0;
        }
        if (0.0..0.02).contains(&s.pos) {
            s.travel_rr = 0.1;
        }
    }));
    let seen: Vec<_> = a
        .contacts
        .found
        .iter()
        .map(|c| (c.kind, c.axle, c.corner, c.laps))
        .collect();
    assert_eq!(
        seen,
        [
            (ContactKind::Floor, Axle::Front, Some(1), 4),
            (ContactKind::Stop, Axle::Rear, None, 4)
        ]
    );
    let advice = advise(&a, &HashMap::new(), &car, &[]);
    assert!(advice.iter().all(|a| a.confidence != Confidence::High));
    let found = moves(&advice);
    assert!(
        found.contains(&(Kind::RideHeight, front, true)),
        "{found:?}"
    );
    assert!(found.contains(&(Kind::Spring, rear, true)), "{found:?}");
    let spring = advice.iter().find(|a| a.step.kind == Kind::Spring).unwrap();
    assert!(spring.corners.is_empty());

    // L'avant glisse et frotte : ne pas assouplir les ressorts avant.
    let soft = Setup {
        settings: vec![setting("SPRING_RATE_LF", Kind::Spring, front, 8, 0, 20)],
        ..setup(5)
    };
    let slides = |rub: bool| {
        run(&stint(4, &|_, s| {
            if first_corner(s) {
                s.steer *= 1.4;
                s.ride_front = if rub { 0.0 } else { 0.05 };
            }
        }))
    };
    let spring = |a: &Analysis| {
        let list = moves(&advise(a, &HashMap::new(), &soft, &[]));
        list.contains(&(Kind::Spring, front, false))
    };
    assert!(spring(&slides(false)));
    assert!(!spring(&slides(true)));

    // Un seul tour touché : c'est un vibreur ou une faute, pas le setup.
    let a = run(&stint(4, &|n, s| {
        if n == 2 && first_corner(s) {
            s.ride_front = 0.0;
        }
    }));
    assert_eq!(a.contacts.found.len(), 1);
    assert!(tips(&a).is_empty());
}

#[test]
fn ne_croit_pas_une_mesure_de_suspension_absurde() {
    let laps = |tweak: &dyn Fn(&mut Sample)| -> Vec<Lap> {
        (1..=3).map(|n| lap(n, 40.0, tweak)).collect()
    };
    // Rien n'est donné : hauteur et course maxi à zéro.
    let none = run(&laps(&|_| {})).contacts;
    assert!(!none.floor_known && !none.stop_known && none.found.is_empty());
    // Mod qui annonce une course plus petite que celle qu'il utilise.
    let broken = run(&laps(&|s| {
        (s.ride_front, s.ride_rear) = (0.05, 0.05);
        (s.stop_fl, s.stop_fr, s.stop_rl, s.stop_rr) = (0.05, 0.05, 0.05, 0.05);
        s.travel_fl = if first_corner(s) { 0.08 } else { 0.03 };
    }))
    .contacts;
    assert!(broken.floor_known && !broken.stop_known && broken.found.is_empty());
}

#[test]
fn dit_si_les_pneus_chauffent_encore() {
    let laps: Vec<Lap> = (1..=3)
        .map(|n| lap(n, 40.0, |s| s.pressure_fl = 25.0 + n as f32))
        .collect();
    let tyre = run(&laps).tyres[0];
    assert!((tyre.rising.unwrap() - 1.0).abs() < 0.01, "{tyre:?}");
    assert!(run(&laps[..1]).tyres[0].rising.is_none());
}

/// Le même circuit, plus un écart de trajectoire dans la ligne droite.
fn swerve(s: &mut Sample) {
    let k = (s.pos - 0.45) / 0.1;
    if (0.0..1.0).contains(&k) {
        s.z += 8.0 * (1.0 - (2.0 * PI * k).cos()) / 2.0;
    }
}

#[test]
fn garde_les_numeros_quelle_que_soit_la_trajectoire() {
    let numbers = |a: &Analysis| {
        let corners = a.corners.iter().map(|c| &c.corner);
        corners
            .map(|c| (c.number, c.apex > 0.6))
            .collect::<Vec<_>>()
    };
    let laps = [lap(1, 40.0, swerve)];
    let seen = |track: &TrackMap| analyse(laps.iter().map(|l| (l, l.status)), track).unwrap();
    assert!(seen(&TrackMap::default()).corners.len() > 2, "faux virages");

    let length = 2.0 * (STRAIGHT + PI * RADIUS);
    let outline = |shift: f32| TrackMap {
        outline: (0..200)
            .map(|i| at(i as f32 * length / 200.0))
            .map(|(x, z, _)| Point { x: x + shift, z })
            .collect(),
        ..Default::default()
    };
    let a = seen(&outline(0.0));
    assert_eq!(numbers(&a), [(1, false), (2, true)]);
    let plain = run(&[lap(1, 40.0, |_| {})]);
    for (a, b) in a.corners.iter().zip(&plain.corners) {
        assert!((a.corner.start() - b.corner.start()).abs() < 0.02);
        assert!((a.corner.end() - b.corner.end()).abs() < 0.02);
        assert_eq!(a.corner.side, b.corner.side);
    }
    // Le tracé d'un autre circuit ne compte pas.
    assert!(seen(&outline(500.0)).corners.len() > 2);
}
