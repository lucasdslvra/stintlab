//! Les pneus : température et pression, comparées à ce que demande la gomme
//! montée. Sans ces repères, l'assistant ne juge pas.

use crate::words::decimal;
use crate::Phrase;
use std::collections::HashSet;
use stintlab_core::setup::TyreTarget;
use stintlab_core::{Frame, Tyre};

/// Le temps que les pneus et le jeu se stabilisent après les stands, en ms.
const SETTLED: u64 = 15_000;
const READY: u64 = 3_000;
const HALF_READY: u64 = 10_000;
/// Marge au-dessus de la plage avant de parler de surchauffe, en °C.
const TOO_HOT: f32 = 3.0;
/// Écart entre deux tours au-delà duquel la pression bouge encore, en psi.
const RISING: f32 = 0.5;
/// Écart à la pression idéale qui ne vaut pas une phrase, en psi.
const TOLERANCE: f32 = 0.7;
/// Écarts entre deux tours d'un pneu stable, en psi et en °C.
const STEADY: (f32, f32) = (0.2, 2.0);
/// Baisse de l'état du pneu qui dépasse le bruit de mesure.
const FADED: f32 = 0.3;
const WHEELS: [&str; 4] = [
    "avant gauche",
    "avant droite",
    "arrière gauche",
    "arrière droite",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Heat {
    Cold,
    Ready,
    Hot,
    /// Les deux pneus de l'essieu ne disent pas la même chose.
    Mixed,
}

/// Moyennes d'un tour, roue par roue.
#[derive(Debug, Clone, Copy, Default)]
struct Means {
    pressure: [f32; 4],
    core: [f32; 4],
    life: [f32; 4],
    count: f32,
}

#[derive(Debug, Default)]
pub struct Gums {
    target: Option<TyreTarget>,
    /// Temps passé en piste depuis les stands, en ms.
    out_ms: u64,
    ready_ms: u64,
    half_ms: u64,
    hot_ms: [u64; 2],
    cooled_ms: [u64; 2],
    /// Surchauffe annoncée, et pas encore levée.
    hot_said: [bool; 2],
    said: HashSet<&'static str>,
    lap: Means,
    /// Tours complets depuis les stands.
    laps: Vec<Means>,
}

impl Gums {
    pub fn fit(&mut self, target: Option<TyreTarget>) {
        self.target = target;
    }

    /// De retour au stand : les pneus repartent de zéro.
    pub fn pit(&mut self) {
        *self = Gums {
            target: self.target,
            ..Default::default()
        };
    }

    /// `half_lap` : la durée d'un demi-tour, en ms.
    pub fn frame(&mut self, f: &Frame, dt: u64, half_lap: u64, racing: bool) -> Option<Phrase> {
        if f.speed < 30.0 {
            return None;
        }
        self.out_ms += dt;
        self.lap.add(&f.tyres);
        let [front, rear] = self.heat(&f.tyres)?;
        let hold = |ms: &mut u64, yes: bool| {
            *ms = if yes { *ms + dt } else { 0 };
            *ms
        };
        let both = (front, rear) == (Heat::Ready, Heat::Ready);
        let one = matches!(
            (front, rear),
            (Heat::Ready, Heat::Cold) | (Heat::Cold, Heat::Ready)
        );
        let (both, one) = (hold(&mut self.ready_ms, both), hold(&mut self.half_ms, one));

        for (i, heat) in [front, rear].into_iter().enumerate() {
            let hot = hold(&mut self.hot_ms[i], heat == Heat::Hot);
            let cooled = hold(&mut self.cooled_ms[i], heat == Heat::Ready);
            if hot >= half_lap && !self.hot_said[i] {
                self.hot_said[i] = true;
                return Some((["P4", "P5"][i], vec![]));
            }
            if cooled >= half_lap && self.hot_said[i] {
                self.hot_said[i] = false;
                return Some(("P7", vec![]));
            }
        }
        if self.out_ms < SETTLED || self.said.contains("P2") {
            return None;
        }
        if (front, rear) == (Heat::Cold, Heat::Cold) && self.laps.is_empty() {
            return self.once(if racing { "R20" } else { "P1" });
        }
        // Une bonne nouvelle seulement s'il a prévenu avant.
        if !self.said.contains("P1") && !self.said.contains("R20") {
            return None;
        }
        if both >= READY {
            return self.once("P2");
        }
        if one >= HALF_READY && self.said.insert("P3") {
            let names = ["avant", "arrière"].map(str::to_string);
            let [a, b] = names;
            return Some((
                "P3",
                if front == Heat::Ready {
                    vec![a, b]
                } else {
                    vec![b, a]
                },
            ));
        }
        None
    }

    /// Un tour vient de finir. `whole` : sans passage par les stands.
    pub fn lap_done(&mut self, whole: bool, racing: bool) -> Option<Phrase> {
        let lap = std::mem::take(&mut self.lap).mean()?;
        if !whole {
            return None;
        }
        let before = self.laps.last().copied();
        self.laps.push(lap);
        let before = before?;
        let moved = |a: &[f32; 4], b: &[f32; 4]| {
            let gaps = a.iter().zip(b).map(|(a, b)| (a - b).abs());
            gaps.fold(0.0, f32::max)
        };
        let pressure = moved(&lap.pressure, &before.pressure);
        if pressure > RISING {
            let up = (0..4).all(|i| lap.pressure[i] >= before.pressure[i]);
            return if up && !racing {
                self.once("P12")
            } else {
                None
            };
        }
        if let Some(phrase) = self.pressures(&lap) {
            return Some(phrase);
        }
        if self.laps.len() >= 5 {
            let [front, rear] = self.faded(self.laps.len());
            let (most, least) = (front.max(rear), front.min(rear));
            if most > 2.0 * FADED && most > 1.5 * least && self.said.insert("P16") {
                let ends = if rear > front {
                    ["arrière", "avant"]
                } else {
                    ["avant", "arrière"]
                };
                return Some(("P16", ends.map(str::to_string).to_vec()));
            }
        }
        let steady = pressure < STEADY.0 && moved(&lap.core, &before.core) < STEADY.1;
        (steady && !self.said.contains("P9")).then(|| self.once("P8"))?
    }

    /// Vrai si les pneus ont baissé sur les derniers tours.
    pub fn fading(&self) -> bool {
        self.laps.len() >= 4 && self.faded(4).into_iter().any(|d| d > FADED)
    }

    /// Baisse moyenne de chaque essieu depuis `n` tours, sans compter la mise
    /// en température, où l'état du pneu monte.
    fn faded(&self, n: usize) -> [f32; 2] {
        let laps = &self.laps[self.laps.len() - n..];
        let axle = |m: &Means, i: usize| (m.life[2 * i] + m.life[2 * i + 1]) / 2.0;
        [0, 1].map(|i| {
            let best = laps.iter().map(|m| axle(m, i)).fold(0.0, f32::max);
            best - laps.last().map_or(best, |m| axle(m, i))
        })
    }

    fn pressures(&mut self, lap: &Means) -> Option<Phrase> {
        let ideal = self.target?.pressure?;
        let gap = |i: usize| lap.pressure[i] - if i < 2 { ideal.front } else { ideal.rear };
        let worst = (0..4).max_by(|a, b| gap(*a).abs().total_cmp(&gap(*b).abs()))?;
        if gap(worst).abs() <= TOLERANCE {
            return self.once("P9");
        }
        let high = gap(worst) > 0.0;
        // L'autre roue du même essieu.
        let other = gap(worst ^ 1);
        if other.abs() > TOLERANCE && (other > 0.0) == high {
            let end = if worst < 2 { "avant" } else { "arrière" };
            let way = if high { "trop hautes" } else { "trop basses" };
            return self
                .said
                .insert("P11")
                .then(|| ("P11", vec![end.into(), way.into()]));
        }
        let way = if high { "trop haute" } else { "trop basse" };
        let by = format!("{} psi", decimal(gap(worst).abs()));
        let values = vec![WHEELS[worst].into(), way.into(), by];
        self.said.insert("P10").then_some(("P10", values))
    }

    fn heat(&self, tyres: &[Tyre; 4]) -> Option<[Heat; 2]> {
        let temps = self.target?.temps?;
        Some([0, 1].map(|i| {
            let (low, high) = temps[i];
            let (a, b) = (tyres[2 * i].core, tyres[2 * i + 1].core);
            if a.max(b) < low {
                Heat::Cold
            } else if a.min(b) > high + TOO_HOT {
                Heat::Hot
            } else if a.min(b) >= low && a.max(b) <= high {
                Heat::Ready
            } else {
                Heat::Mixed
            }
        }))
    }

    /// Ce qu'on peut dire des pneus en ce moment.
    pub fn state(&self, tyres: &[Tyre; 4]) -> Option<&'static str> {
        Some(match self.heat(tyres)? {
            [Heat::Hot, _] | [_, Heat::Hot] => "pneus trop chauds",
            [Heat::Cold, Heat::Cold] => "pneus froids",
            [Heat::Ready, Heat::Ready] => "pneus à bonne température",
            _ => return None,
        })
    }

    fn once(&mut self, id: &'static str) -> Option<Phrase> {
        self.said.insert(id).then_some((id, vec![]))
    }
}

impl Means {
    fn add(&mut self, tyres: &[Tyre; 4]) {
        for (i, t) in tyres.iter().enumerate() {
            self.pressure[i] += t.pressure;
            self.core[i] += t.core;
            self.life[i] += t.life;
        }
        self.count += 1.0;
    }

    fn mean(self) -> Option<Self> {
        let by = |v: [f32; 4]| v.map(|v| v / self.count);
        (self.count > 0.0).then(|| Means {
            pressure: by(self.pressure),
            core: by(self.core),
            life: by(self.life),
            count: 1.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stintlab_core::setup::IdealPressure;

    struct Car(Gums, Frame);

    impl Car {
        fn new() -> Self {
            let mut gums = Gums::default();
            gums.fit(Some(TyreTarget {
                pressure: Some(IdealPressure {
                    front: 26.0,
                    rear: 27.0,
                }),
                temps: Some([(80.0, 100.0), (80.0, 100.0)]),
            }));
            let mut f = Frame {
                speed: 150.0,
                ..Default::default()
            };
            f.tyres.iter_mut().for_each(|t| t.life = 99.0);
            Car(gums, f)
        }

        /// Roule avec ces températures et rend ce qui est dit.
        fn run(&mut self, seconds: u64, core: [f32; 4]) -> Vec<&'static str> {
            (0..4).for_each(|i| self.1.tyres[i].core = core[i]);
            (0..seconds * 10)
                .filter_map(|_| self.0.frame(&self.1, 100, 40_000, false))
                .map(|p| p.0)
                .collect()
        }

        fn lap(&mut self, pressure: [f32; 4]) -> Option<Phrase> {
            (0..4).for_each(|i| self.1.tyres[i].pressure = pressure[i]);
            self.run(20, [70.0; 4]);
            self.0.lap_done(true, false)
        }
    }

    #[test]
    fn suit_la_mise_en_temperature() {
        let mut c = Car::new();
        assert_eq!(c.run(20, [60.0; 4]), ["P1"]);
        assert_eq!(c.run(20, [85.0, 86.0, 70.0, 71.0]), ["P3"]);
        assert_eq!(c.run(20, [90.0; 4]), ["P2"]);
        assert_eq!(c.run(60, [90.0, 90.0, 110.0, 109.0]), ["P5"]);
        assert_eq!(c.run(60, [90.0; 4]), ["P7"]);
        assert!(
            c.run(60, [101.0; 4]).is_empty(),
            "juste au-dessus, ça ne compte pas"
        );
        c.0.fit(None);
        c.0.pit();
        assert!(c.run(60, [20.0; 4]).is_empty(), "sans repère, il se tait");
    }

    #[test]
    fn juge_les_pressions_une_fois_stables() {
        let mut c = Car::new();
        assert_eq!(c.lap([24.0; 4]), None, "un seul tour");
        assert_eq!(c.lap([25.0, 25.0, 26.6, 26.6]), Some(("P12", vec![])));
        let (id, said) = c.lap([25.1, 25.2, 26.8, 26.9]).unwrap();
        assert_eq!((id, said[1].as_str()), ("P11", "trop basses"));
        let (id, said) = c.lap([25.6, 25.5, 27.0, 28.2]).map_or(("", vec![]), |p| p);
        assert_eq!((id, said.len()), ("", 0), "ça bouge encore");
        let (id, said) = c.lap([25.6, 25.5, 27.0, 28.2]).unwrap();
        assert_eq!(
            (id, said.join(" ")),
            ("P10", "arrière droite trop haute 1,2 psi".into())
        );
        assert_eq!(c.lap([25.8, 25.9, 27.0, 27.8]), None, "déjà dit");
        assert_eq!(c.lap([25.8, 25.9, 27.0, 27.4]).unwrap().0, "P9");
    }

    #[test]
    fn voit_les_pneus_baisser() {
        let mut c = Car::new();
        c.0.fit(None);
        let mut said = Vec::new();
        for i in 0..6 {
            (0..4)
                .for_each(|w| c.1.tyres[w].life = 99.0 - i as f32 * if w < 2 { 0.05 } else { 0.2 });
            said.extend(c.lap([26.0; 4]).map(|p| p.0));
        }
        assert_eq!(said, ["P8", "P16"]);
        assert!(c.0.fading());
    }
}
