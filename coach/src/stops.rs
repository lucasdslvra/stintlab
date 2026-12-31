//! Les arrêts au stand en course : ceux du plan que le pilote a choisi, sinon
//! ceux que l'essence impose.

use crate::words::{count, decimal};
use crate::Phrase;
use serde::{Deserialize, Serialize};
use stintlab_core::Frame;

/// Il manque trop d'essence pour finir en économisant, en part du total.
const TOO_SHORT: f32 = 0.08;
/// Petite réserve gardée dans le réservoir, en tours.
const RESERVE: f32 = 0.1;
/// Essence remise en plus de ce qu'il faut, en tours.
const SPARE: f32 = 0.5;
/// Consommation au-dessus du plan qui vaut d'être dite.
const THIRSTY: f32 = 1.05;
/// « Rentre maintenant » se dit tant que l'entrée est à cette distance, en ms.
const ENTRY: std::ops::Range<f32> = 3_000.0..8_000.0;
/// Un undercut n'avance pas l'arrêt prévu de plus de tours que ça.
const EARLY: u32 = 5;
/// Immobile depuis ce temps devant son stand, l'arrêt est fait, en ms.
const HALTED: u64 = 1_000;
/// Immobile sur la grille depuis ce temps, en ms.
const GRID: u64 = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    /// Tours bouclés au moment de s'arrêter.
    pub after: u32,
    /// Pneus neufs.
    pub tyres: bool,
    /// Temps perdu, en ms. 0 s'il est inconnu.
    #[serde(default)]
    pub lost_ms: f32,
}

/// Les arrêts prévus par le pilote avec le calcul de course.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Plan {
    pub stops: Vec<Stop>,
    /// Consommation prévue, en litres par tour.
    pub per_lap: f32,
    /// Arrêts déjà faits quand ce plan a été calculé.
    #[serde(default)]
    pub done: usize,
    /// De quoi juger un undercut, en ms : l'usure par tour (0 si elle est
    /// inconnue), le premier tour en pneus froids, et le coût habituel d'un
    /// arrêt.
    #[serde(default)]
    pub wear_ms: f32,
    #[serde(default)]
    pub cold_ms: f32,
    #[serde(default)]
    pub usual_ms: f32,
}

/// Ce qu'on sait de l'essence sur la ligne.
#[derive(Debug, Clone, Copy)]
pub struct Tank {
    pub fuel: f32,
    /// 0 si le jeu ne la donne pas.
    pub size: f32,
    pub per_lap: Option<f32>,
    /// Tours qu'il reste à faire.
    pub to_go: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Due {
    after: u32,
    /// `None` quand c'est l'essence qui l'impose.
    tyres: Option<bool>,
    /// Tours à couvrir après l'arrêt, jusqu'au suivant ou à l'arrivée.
    next: Option<u32>,
}

impl Tank {
    /// Ce qu'il en restera dans quelques tours.
    fn after(self, laps: u32) -> Self {
        Tank {
            fuel: self.fuel - laps as f32 * self.per_lap.unwrap_or(0.0),
            ..self
        }
    }
}

/// Le prochain arrêt, pour en parler.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Next {
    /// Tours bouclés au moment de s'arrêter.
    pub after: u32,
    pub tyres: bool,
    pub fuel: bool,
}

/// Essence à ajouter à l'arrêt, en litres.
fn refill(tank: Tank, due: Due) -> Option<i32> {
    let (per_lap, next) = (tank.per_lap?, due.next?);
    let left = tank.fuel;
    let mut add = (next as f32 + SPARE) * per_lap - left.max(0.0);
    if tank.size > 0.0 {
        add = add.min(tank.size - left);
    }
    (add >= 1.0).then_some(add.ceil() as i32)
}

fn litres(n: i32) -> String {
    count(n, "litre", "litres")
}

#[derive(Debug, Default)]
pub struct Stops {
    pub plan: Plan,
    /// Arrêts faits.
    made: usize,
    /// Un arrêt a peut-être gardé les mêmes pneus.
    worn: bool,
    due: Option<Due>,
    /// Tour où l'on a dit de rentrer, et où l'on a dit « maintenant ».
    called: Option<u32>,
    pressed: Option<u32>,
    warned: bool,
    late: bool,
    thirsty: bool,
    tank: Option<Tank>,
    /// Où commence la voie des stands, si on l'a déjà vue.
    pub entry: Option<f32>,
    last: Option<(bool, f32)>,
    halted: u64,
    arrived: bool,
    /// Place sur la grille, et depuis combien de temps.
    grid: (u32, u64),
    window: bool,
    closing: bool,
    served: Option<bool>,
}

impl Stops {
    /// Un arrêt est prévu : le compte à rebours de l'essence n'apporte rien.
    pub fn due(&self) -> bool {
        self.due.is_some()
    }

    /// L'arrêt prévu au plan, `i` arrêts après le prochain.
    fn planned(&self, i: usize) -> Option<&Stop> {
        self.plan
            .stops
            .get(self.made.saturating_sub(self.plan.done) + i)
    }

    /// Le prochain arrêt, `Some(None)` s'il n'y en a pas besoin. `None` tant
    /// qu'on ne peut pas le savoir.
    pub fn ahead(&self, lap: u32) -> Option<Option<Next>> {
        let tank = self.tank?;
        let Some(due) = self.due else {
            tank.per_lap.zip(tank.to_go)?;
            return Some(None);
        };
        let then = tank.after(due.after.saturating_sub(lap));
        Some(Some(Next {
            after: due.after,
            tyres: due.tyres == Some(true),
            fuel: refill(then, due).is_some(),
        }))
    }

    /// Ce que coûte mon prochain arrêt, en ms.
    pub fn cost(&self) -> f32 {
        self.planned(0)
            .map(|s| s.lost_ms)
            .filter(|ms| *ms > 0.0)
            .unwrap_or(self.plan.usual_ms)
    }

    /// Tous les arrêts faits ont changé les pneus.
    pub fn fresh(&self) -> bool {
        !self.worn
    }

    /// Le premier et le dernier tour à la fin desquels l'arrêt prévu, qui change
    /// les pneus, peut se faire. `lap` : tours bouclés.
    pub fn window(&self, lap: u32) -> Option<(u32, u32)> {
        let (due, tank) = (self.due?, self.tank?);
        // Plus on s'arrête tôt, plus il faut d'essence pour la suite.
        let spare = tank.size / tank.per_lap? - due.next? as f32;
        if due.tyres != Some(true) || spare < 0.0 {
            return None;
        }
        let first = due.after.saturating_sub(EARLY.min(spare as u32));
        let first = first.max(lap + 1);
        (first <= due.after).then_some((first, due.after))
    }

    /// Il peut avancer son arrêt à la fin de ce tour.
    pub fn can_enter(&self, lap: u32) -> bool {
        self.window(lap)
            .is_some_and(|(first, last)| first == lap + 1 && first < last)
    }

    /// Il a l'essence pour finir ce tour et en faire `laps` de plus.
    pub fn can_stay(&self, laps: u32) -> bool {
        let planned = self.due.is_some_and(|d| d.tyres == Some(true));
        let range = self.tank.and_then(|t| Some(t.fuel / t.per_lap?));
        planned && range.is_some_and(|r| r - RESERVE >= (laps + 1) as f32)
    }

    /// `lap_ms` : le temps d'un tour normal.
    pub fn frame(&mut self, f: &Frame, dt: u64, racing: bool, lap_ms: Option<i32>) -> Vec<Phrase> {
        let mut out = Vec::new();
        let before = self.last.replace((f.in_pit, f.pos));
        // Un retour au stand par le menu est un saut, pas une entrée.
        let rolled =
            before.is_some_and(|(_, p)| (f.pos - p).rem_euclid(1.0) < 0.01 && f.speed > 30.0);
        let entered = f.in_pit && rolled && before.is_some_and(|(pit, _)| !pit);
        if entered {
            self.entry = Some(f.pos);
        }
        if !racing {
            return out;
        }
        self.start(f, dt, &mut out);
        if entered {
            (self.arrived, self.halted) = (true, 0);
            out.extend(self.service(f));
        }
        if f.in_pit {
            self.halted = if f.speed < 3.0 { self.halted + dt } else { 0 };
            if self.arrived && self.halted >= HALTED {
                // Un passage sans s'arrêter ne compte pas.
                self.arrived = false;
                self.made += 1;
                self.worn |= self.due.is_none_or(|d| d.tyres != Some(true));
                // Le prochain se calcule sur la ligne.
                (self.due, self.tank) = (None, None);
                (self.warned, self.late) = (false, false);
            }
            return out;
        }
        self.arrived = false;
        let lap = f.completed_laps;
        if !self.due.is_some_and(|d| lap + 1 >= d.after) {
            return out;
        }
        if f.pos >= 0.5 && f.pos < 0.9 && self.called != Some(lap) {
            self.called = Some(lap);
            out.push(("R12", vec![]));
        }
        if let (Some(entry), Some(ms)) = (self.entry, lap_ms) {
            let ahead = (entry - f.pos).rem_euclid(1.0) * ms as f32;
            // Une entrée juste après la ligne se présente au tour suivant.
            let same = f.pos >= 0.5;
            if same && ENTRY.contains(&ahead) && self.pressed != Some(lap) {
                self.pressed = Some(lap);
                out.push(("R13", vec![]));
            }
        }
        out
    }

    /// La grille et l'arrêt obligatoire, tels que le jeu les annonce.
    fn start(&mut self, f: &Frame, dt: u64, out: &mut Vec<Phrase>) {
        let waiting = f.completed_laps == 0 && f.speed < 1.0 && !f.in_pit;
        let placed = f.cars > 1 && (1..=f.cars).contains(&f.position);
        if waiting && placed {
            let (place, held) = self.grid;
            let held = if place == f.position { held } else { 0 };
            if held < GRID && held + dt >= GRID {
                let place = crate::words::ordinal(place);
                out.push(("R1", vec![place, f.cars.to_string()]));
            }
            self.grid = (f.position, held + dt);
        }
        let was = self.served.replace(f.pit_done);
        if was == Some(false) && f.pit_done {
            out.push(("R18", vec![]));
        }
    }

    /// À l'entrée des stands : quoi demander aux mécaniciens.
    fn service(&self, f: &Frame) -> Vec<Phrase> {
        let Some(mut due) = self.due else {
            return Vec::new();
        };
        // Rentré plus tôt que prévu : il faut couvrir aussi ces tours-là.
        let lap = f.completed_laps + u32::from(f.pos >= 0.5);
        due.next = due.next.map(|n| n + due.after.saturating_sub(lap));
        let litres = self.tank.and_then(|t| refill(t, due)).map(litres);
        let what = match due.tyres {
            Some(true) => Some(("R14", vec![])),
            Some(false) if litres.is_some() => Some(("R15", vec![])),
            _ => litres.map(|l| ("E9", vec![l])),
        };
        what.into_iter().collect()
    }

    pub fn lap_done(&mut self, f: &Frame, tank: Tank) -> Vec<Phrase> {
        let mut out = Vec::new();
        let lap = f.completed_laps;
        self.tank = Some(tank);
        self.mandatory(f, &mut out);
        let old = self.due;
        self.due = self.next(lap, &tank);
        let used = tank.per_lap.filter(|_| self.plan.per_lap > 0.0);
        if used.is_some_and(|u| u > self.plan.per_lap * THIRSTY) && !self.thirsty {
            self.thirsty = true;
            let more = tank.per_lap.unwrap_or(0.0) - self.plan.per_lap;
            out.push(("E10", vec![decimal(more.max(0.1))]));
        }
        let Some(due) = self.due else {
            return out;
        };
        let missed = old.is_some_and(|d| d.after <= lap) && !f.in_pit;
        if missed {
            // Une seule fois : ensuite, « rentre à la fin de ce tour » suffit.
            if !std::mem::replace(&mut self.late, true) {
                out.push(("R19", vec![]));
            }
        } else if due.after == lap + 2 && !std::mem::replace(&mut self.warned, true) {
            out.push(("R11", vec![]));
            // Ce qu'il restera d'essence dans deux tours.
            out.extend(refill(tank.after(2), due).map(|l| ("E9", vec![litres(l)])));
        }
        out
    }

    fn next(&self, lap: u32, tank: &Tank) -> Option<Due> {
        let end = tank.to_go.map(|n| lap + n);
        let planned = self.planned(0).filter(|s| {
            // Une course plus courte que prévu peut se passer de cet arrêt.
            end.is_none_or(|end| s.after < end)
        });
        let fuel = tank.per_lap.filter(|p| *p > 0.0).and_then(|per_lap| {
            let whole = tank.to_go? as f32 * per_lap;
            // Le dernier tour se finit, ou pas : s'arrêter n'aide plus.
            let short = whole - tank.fuel > TOO_SHORT * whole && tank.to_go? > 1;
            let laps = (tank.fuel / per_lap - RESERVE).max(1.0) as u32;
            short.then_some(lap + laps)
        });
        let after = match (planned.map(|s| s.after.max(lap + 1)), fuel) {
            (Some(a), Some(b)) => a.min(b),
            (a, b) => a.or(b)?,
        };
        let following = self.planned(1).map(|s| s.after);
        let until = match (following.filter(|_| planned.is_some()), end) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        Some(Due {
            after,
            tyres: planned.map(|s| s.tyres),
            next: until.map(|u| u.saturating_sub(after)).filter(|n| *n > 0),
        })
    }

    /// Seulement pour une course en tours : l'unité de la fenêtre d'une course
    /// à la durée n'est pas connue.
    fn mandatory(&mut self, f: &Frame, out: &mut Vec<Phrase>) {
        let (open, close) = f.pit_window;
        let set = f.race_laps > 0 && !f.timed_race && open > 0 && close > open;
        if !set || close >= f.race_laps || f.pit_done {
            return;
        }
        let inside = (open..close).contains(&f.completed_laps);
        if inside && !std::mem::replace(&mut self.window, true) {
            out.push(("R16", vec![]));
        }
        if f.completed_laps + 2 == close && !std::mem::replace(&mut self.closing, true) {
            out.push(("R17", vec![]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Race {
        stops: Stops,
        f: Frame,
        /// Le pilote obéit quand on lui dit de rentrer.
        obeys: bool,
    }

    impl Race {
        fn new(laps: u32, fuel: f32, plan: Plan) -> Self {
            Race {
                stops: Stops {
                    plan,
                    ..Stops::default()
                },
                f: Frame {
                    race_laps: laps,
                    fuel,
                    speed: 150.0,
                    ..Default::default()
                },
                obeys: true,
            }
        }

        /// Un tour à 3 litres. Les stands s'ouvrent à 95 % du tour et leur
        /// sortie est à 5 %.
        fn lap(&mut self) -> Vec<String> {
            let mut said = Vec::new();
            let mut told = false;
            for i in 0..1_000 {
                let f = &mut self.f;
                f.pos = i as f32 / 1_000.0;
                f.fuel -= 0.003;
                f.in_pit = (f.in_pit && f.pos < 0.05) || (told && self.obeys && f.pos >= 0.95);
                let stopped = f.in_pit && f.pos == 0.02;
                f.speed = if f.in_pit { 80.0 } else { 150.0 };
                said.extend(self.stops.frame(f, 90, true, Some(90_000)));
                if stopped {
                    f.speed = 0.0;
                    for _ in 0..20 {
                        said.extend(self.stops.frame(f, 90, true, Some(90_000)));
                    }
                    f.fuel = 60.0;
                }
                told |= said.iter().any(|(id, _)| *id == "R12");
            }
            self.f.completed_laps += 1;
            let tank = Tank {
                fuel: self.f.fuel,
                size: 60.0,
                per_lap: Some(3.0),
                to_go: Some(self.f.race_laps - self.f.completed_laps),
            };
            said.extend(self.stops.lap_done(&self.f, tank));
            let show = |(id, v): (&str, Vec<String>)| format!("{id} {}", v.concat());
            said.into_iter()
                .map(|p| show(p).trim_end().to_string())
                .collect()
        }

        fn laps(&mut self, n: usize) -> Vec<Vec<String>> {
            (0..n).map(|_| self.lap()).collect()
        }
    }

    const NONE: [&str; 0] = [];

    #[test]
    fn l_essence_impose_un_arret() {
        // 10 tours d'essence pour 15 tours de course.
        let mut r = Race::new(15, 31.0, Plan::default());
        let said = r.laps(15);
        assert_eq!(said[..7].concat(), NONE);
        assert_eq!(said[7], ["R11", "E9 16 litres"]);
        assert_eq!(said[8], NONE);
        // L'entrée n'est connue qu'une fois empruntée.
        assert_eq!(said[9], ["R12", "E9 13 litres"]);
        assert_eq!(said[10..].concat(), NONE, "de quoi finir");
    }

    #[test]
    fn suit_le_plan_du_pilote() {
        let stop = |after, tyres| Stop {
            after,
            tyres,
            lost_ms: 0.0,
        };
        let plan = Plan {
            stops: vec![stop(4, false), stop(8, true), stop(30, true)],
            per_lap: 2.5,
            ..Plan::default()
        };
        let mut r = Race::new(12, 60.0, plan);
        let said = r.laps(12);
        assert_eq!(said[0], ["E10 0,5"]);
        assert_eq!(said[1], ["R11"], "assez d'essence");
        assert_eq!(said[3], ["R12"]);
        assert_eq!(said[5], ["R11"]);
        assert_eq!(said[7], ["R12", "R13", "R14"]);
        assert_eq!(
            said[8..].concat(),
            NONE,
            "le troisième tombe après l'arrivée"
        );
    }

    #[test]
    fn rappelle_un_arret_rate() {
        let plan = Plan {
            stops: vec![Stop {
                after: 3,
                tyres: true,
                lost_ms: 0.0,
            }],
            per_lap: 3.0,
            ..Plan::default()
        };
        let mut r = Race::new(12, 60.0, plan);
        r.obeys = false;
        let said = r.laps(5);
        assert_eq!(said[2], ["R12", "R19"]);
        assert_eq!(said[3], ["R12"]);
        r.obeys = true;
        assert_eq!(r.lap(), ["R12", "R14"]);
        assert_eq!(r.laps(3).concat(), NONE);
    }

    #[test]
    fn annonce_la_grille_et_l_arret_obligatoire() {
        let mut s = Stops::default();
        let mut f = Frame {
            position: 5,
            cars: 20,
            race_laps: 20,
            pit_window: (5, 10),
            ..Default::default()
        };
        let said: Vec<_> = (0..90).flat_map(|_| s.frame(&f, 90, true, None)).collect();
        assert_eq!(said, [("R1", vec!["cinquième".to_string(), "20".into()])]);
        let tank = Tank {
            fuel: 60.0,
            size: 60.0,
            per_lap: None,
            to_go: None,
        };
        let mut heard = Vec::new();
        for lap in 1..12 {
            f.completed_laps = lap;
            heard.extend(s.lap_done(&f, tank).iter().map(|p| (p.0, lap)));
        }
        assert_eq!(heard, [("R16", 5), ("R17", 8)]);
        f.pit_done = true;
        assert_eq!(s.frame(&f, 90, true, None)[0].0, "R18");
    }
}
