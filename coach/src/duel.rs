//! Undercut et overcut en course : faut-il s'arrêter avant ou après l'autre ?
//! Le calcul est celui de l'écran Stratégie, `app/src/duel.ts`.

use crate::stops::Stops;
use crate::words::count;
use crate::Phrase;
use std::collections::HashSet;
use stintlab_core::{Frame, Supplies, Traffic};
use stintlab_engine::{CarView, Race, RaceView};

/// Marge avant de dire que ça passe, en ms.
const MARGIN: f32 = 500.0;
/// Tours d'écart entre les deux arrêts qu'on envisage.
const WAIT: u32 = 3;
const OVERCUT_WAIT: u32 = 5;
/// Ressortir plus près que ça derrière une voiture gâche les pneus neufs.
const TRAFFIC: f32 = 2_000.0;
/// Le verdict tombe à cet endroit du tour : l'écart est mesuré, et il reste le
/// temps de préparer l'entrée aux stands.
const VERDICT: std::ops::Range<f32> = 0.3..0.8;
/// Jusque-là, on attend la sortie d'un adversaire arrêté aux stands.
const PATIENCE: f32 = 0.7;

/// Plus loin, une voiture arrêtée ne change rien au verdict, en ms.
const LONG: f32 = 60_000.0;

/// Temps donnés par le pilote ou mesurés sur ses chronos, en ms.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Costs {
    /// Perdu par tour de pneus. 0 : inconnu, donc aucun verdict.
    pub wear: f32,
    /// Perdu au premier tour en pneus froids.
    pub cold: f32,
    /// Perdu par un arrêt habituel, puis par mon prochain.
    pub usual: f32,
    pub next: f32,
}

#[derive(Debug, Clone, Copy)]
struct Side {
    pace: Option<i32>,
    age: Option<u32>,
}

/// Temps perdu par tour par celui qui garde ses pneus face à celui qui en a
/// des neufs.
fn edge(stays: Side, stops: Side, wear: f32) -> Option<f32> {
    let (old, new) = (stays.age? as f32, stops.age? as f32);
    // Sans les deux rythmes, on les suppose égaux à pneus égaux.
    let gap = match (stays.pace, stops.pace) {
        (Some(a), Some(b)) => (a - b) as f32,
        _ => wear * (old - new),
    };
    (wear > 0.0).then_some(gap + wear * (new + 1.0))
}

/// Tours que l'autre doit attendre pour que l'undercut passe, 0 s'il ne passe
/// pas. `None` si l'usure ou l'âge des pneus est inconnu.
fn undercut(chaser: Side, leader: Side, gap: f32, c: &Costs) -> Option<u32> {
    let each = edge(leader, chaser, c.wear)?;
    let need = gap + c.cold + MARGIN;
    Some((1..=WAIT).find(|n| each * *n as f32 >= need).unwrap_or(0))
}

#[derive(Debug, PartialEq)]
enum Overcut {
    /// Tours à rouler de plus que l'autre.
    Stay(u32),
    /// Chaque tour de plus fait perdre du temps.
    Costly,
    Short,
}

fn overcut(chaser: Side, leader: Side, gap: f32, c: &Costs) -> Option<Overcut> {
    let each = edge(chaser, leader, c.wear)?;
    let gain = |n: u32| c.cold - each * n as f32;
    Some(
        match (1..=OVERCUT_WAIT).find(|n| gain(*n) >= gap + MARGIN) {
            Some(n) => Overcut::Stay(n),
            None if each > 0.0 && gain(1) < 0.0 => Overcut::Costly,
            None => Overcut::Short,
        },
    )
}

/// Avance de la voiture de devant si je m'arrête maintenant.
fn traffic(cars: &[CarView], stop: f32) -> Option<f32> {
    let gaps = || cars.iter().filter_map(|c| Some(c.gap_ms? as f32));
    gaps()
        .map(|g| g + stop)
        .filter(|g| *g > 0.0)
        .min_by(f32::total_cmp)
}

#[derive(Debug, Default)]
pub struct Duel {
    race: Race,
    pub costs: Costs,
    /// Dernier tour jugé.
    judged: Option<u32>,
    /// Déjà dit, pour une voiture et un nombre d'arrêts de chacun.
    said: HashSet<(&'static str, u32, u32, u32)>,
    /// La voiture que je suivais, entrée aux stands.
    pitting: Option<u32>,
}

impl Duel {
    /// L'essence et les pneus des voitures, quand le jeu les donne.
    pub fn supplies(&mut self, all: Vec<Supplies>) {
        self.race.supplies(all);
    }

    pub fn frame(&mut self, f: &Frame, traffic: Option<Traffic>, stops: &Stops) -> Vec<Phrase> {
        let seen = traffic.is_some();
        self.race.frame(f, traffic);
        if !seen || f.in_pit {
            return Vec::new();
        }
        let view = self.race.view();
        let mut out = Vec::new();
        out.extend(self.exit(&view));
        self.costs.next = stops.cost();
        // Pendant un arrêt, l'écart ne veut rien dire.
        let near = |c: &CarView| c.gap_ms.is_some_and(|g| (g.abs() as f32) < LONG);
        let waiting = view.cars.iter().any(|c| c.in_pit && near(c)) && f.pos < PATIENCE;
        if VERDICT.contains(&f.pos) && !waiting && self.judged != Some(view.laps) {
            self.judged = Some(view.laps);
            // Un arrêt sans changer de pneus, ou qu'on n'a pas compris : l'âge
            // des miens n'est plus sûr.
            if view.laps > 0 && self.costs.wear > 0.0 && stops.fresh() {
                out.extend(self.attack(&view, stops));
                out.extend(self.defend(&view, stops));
            }
        }
        out
    }

    /// La voiture que je suivais ressort des stands.
    fn exit(&mut self, view: &RaceView) -> Option<Phrase> {
        if let Some(id) = self.pitting {
            let car = view.cars.iter().find(|c| c.id == id);
            if car.is_some_and(|c| c.in_pit) {
                return None;
            }
            self.pitting = None;
            let gap = car.filter(|c| c.laps_ahead == 0)?.gap_ms?;
            return Some((if gap > 0 { "R29" } else { "R30" }, vec![]));
        }
        let ahead = view
            .cars
            .iter()
            .filter(|c| c.laps_ahead == 0 && c.gap_ms.is_some_and(|g| g > 0))
            .min_by_key(|c| c.gap_ms)?;
        self.pitting = (ahead.in_pit && ahead.stops > 0).then_some(ahead.id);
        None
    }

    /// L'écart une fois que chacun aura fait le même nombre d'arrêts.
    fn net(&self, view: &RaceView, car: &CarView) -> Option<f32> {
        let stops = car.stops as f32 - view.stops as f32;
        // Ce que je dois encore perdre, ou ce que l'autre perdra s'il s'est
        // moins arrêté que moi.
        let each = match stops < 0.0 {
            true => self.costs.usual,
            false => self.costs.next,
        };
        Some(car.gap_ms? as f32 + stops * each)
    }

    /// La voiture la plus proche devant (1) ou derrière (-1), et l'écart net.
    fn near<'a>(&self, view: &'a RaceView, way: f32) -> Option<(&'a CarView, f32)> {
        view.cars
            .iter()
            .filter(|c| c.laps_ahead == 0 && !c.in_pit)
            .filter_map(|c| Some((c, self.net(view, c)? * way)))
            .filter(|(_, gap)| *gap > 0.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    fn once(&mut self, id: &'static str, view: &RaceView, car: &CarView) -> bool {
        self.said.insert((id, car.id, car.stops, view.stops))
    }

    fn attack(&mut self, view: &RaceView, stops: &Stops) -> Option<Phrase> {
        let (car, gap) = self.near(view, 1.0)?;
        let (me, him) = (mine(view), side(car));
        if car.stops == view.stops {
            let pass = undercut(me, him, gap, &self.costs)? == 1;
            let clear = traffic(&view.cars, self.costs.next).is_none_or(|g| g >= TRAFFIC);
            // S'il doit rentrer en même temps que moi, je n'y gagne rien.
            let waits = car.stock.fuel_until.is_none_or(|last| last > view.laps + 1);
            let go = pass && clear && waits && stops.can_enter(view.laps);
            return (go && self.once("R24", view, car)).then_some(("R24", vec![]));
        }
        if car.stops < view.stops {
            return None;
        }
        match overcut(me, him, gap, &self.costs)? {
            Overcut::Stay(n) if stops.can_stay(n) && self.once("R25", view, car) => {
                Some(("R25", vec![count(n as i32, "tour", "tours")]))
            }
            Overcut::Costly if stops.can_enter(view.laps) && self.once("R26", view, car) => {
                Some(("R26", vec![]))
            }
            _ => None,
        }
    }

    fn defend(&mut self, view: &RaceView, stops: &Stops) -> Option<Phrase> {
        let (car, gap) = self.near(view, -1.0)?;
        // Sans arrêt possible, prévenir ne sert à rien.
        if car.stops < view.stops || !stops.can_enter(view.laps) {
            return None;
        }
        let trying = car.stops > view.stops;
        // Ses pneus ne sont froids qu'au premier tour après son arrêt.
        let warm = trying && car.age.is_some_and(|a| a > 0);
        let costs = Costs {
            cold: if warm { 0.0 } else { self.costs.cold },
            ..self.costs
        };
        let laps = undercut(side(car), mine(view), gap, &costs)?;
        let id = match trying {
            true if laps > 0 => "R28",
            false if laps == 1 => "R27",
            _ => return None,
        };
        self.once(id, view, car).then_some((id, vec![]))
    }
}

fn mine(view: &RaceView) -> Side {
    Side {
        pace: view.pace_ms,
        age: view.age,
    }
}

fn side(car: &CarView) -> Side {
    Side {
        pace: car.pace_ms,
        age: car.age,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stops::{Plan, Stop, Tank};
    use stintlab_core::{Physics, Rival};

    fn car(age: u32, pace: Option<i32>) -> Side {
        Side {
            age: Some(age),
            pace,
        }
    }

    fn costs(wear: f32, cold: f32) -> Costs {
        Costs {
            wear,
            cold,
            usual: 30_000.0,
            next: 0.0,
        }
    }

    /// Les mêmes cas que `app/src/duel.test.ts`.
    #[test]
    fn calcule_comme_l_ecran_strategie() {
        let same = |age| (car(age, None), car(age, None));
        let under = |(a, b), gap, c| undercut(a, b, gap, &c);
        assert_eq!(under(same(15), 500.0, costs(100.0, 500.0)), Some(1));
        assert_eq!(under(same(15), 2_000.0, costs(100.0, 500.0)), Some(2));
        assert_eq!(under(same(5), 1_000.0, costs(100.0, 500.0)), Some(0));
        let paced = (car(5, Some(90_000)), car(5, Some(90_500)));
        assert_eq!(under(paced, 500.0, costs(100.0, 0.0)), Some(1));
        let unknown = Side {
            age: None,
            pace: None,
        };
        assert_eq!(
            under((car(5, None), unknown), 500.0, costs(100.0, 500.0)),
            None
        );
        assert_eq!(under(same(5), 500.0, costs(0.0, 500.0)), None);

        let over = |(a, b), gap, c| overcut(a, b, gap, &c);
        let stay = |n| Some(Overcut::Stay(n));
        assert_eq!(over(same(3), 500.0, costs(50.0, 2_000.0)), stay(1));
        assert_eq!(
            over(same(20), 500.0, costs(100.0, 1_000.0)),
            Some(Overcut::Costly)
        );
        let paced = (car(5, Some(89_000)), car(5, Some(90_000)));
        assert_eq!(over(paced, 800.0, costs(50.0, 0.0)), stay(2));
    }

    const LAP: i32 = 60_000;

    /// Une voiture à temps constant ; `stop` : le tour qu'elle finit au stand,
    /// où elle perd 30 s.
    fn rival(id: u32, ms: i32, lead: i32, stop: Option<i32>) -> Rival {
        let mut at = (ms + lead).max(0);
        let mut in_pit = false;
        if let Some(line) = stop.map(|s| s * LAP) {
            let wait = at - (line - 1_000);
            in_pit = (0..32_000).contains(&wait);
            at -= wait.clamp(0, 30_000);
        }
        let (laps, pos) = ((at / LAP) as u32, (at % LAP) as f32 / LAP as f32);
        Rival {
            id,
            laps,
            pos,
            last_ms: if laps > 0 { LAP } else { 0 },
            in_pit,
            speed: 150.0,
            ..Rival::default()
        }
    }

    /// Roule `laps` tours avec une voiture 0,6 s devant et une 1 s derrière.
    fn drive(costs: Costs, pits: [Option<i32>; 2], planned: u32, laps: i32) -> Vec<String> {
        drive_with(costs, pits, planned, laps, None)
    }

    /// `range` : tours que la voiture de devant peut faire avec son essence.
    fn drive_with(
        costs: Costs,
        pits: [Option<i32>; 2],
        planned: u32,
        laps: i32,
        range: Option<f32>,
    ) -> Vec<String> {
        let mut stops = Stops::default();
        stops.plan = Plan {
            stops: vec![Stop {
                after: planned,
                tyres: true,
                lost_ms: 30_000.0,
            }],
            per_lap: 2.0,
            ..Plan::default()
        };
        let mut duel = Duel {
            costs,
            ..Duel::default()
        };
        let mut out = Vec::new();
        for ms in (0..laps * LAP).step_by(50) {
            let me = rival(0, ms, 0, None);
            let f = Frame {
                completed_laps: me.laps,
                current_ms: ms % LAP,
                last_ms: me.last_ms,
                pos: me.pos,
                race_laps: 30,
                speed: 150.0,
                ..Frame::default()
            };
            if me.laps > 0 && ms % LAP == 0 {
                let tank = Tank {
                    fuel: 50.0,
                    size: 60.0,
                    per_lap: Some(2.0),
                    to_go: Some(30 - me.laps),
                };
                stops.lap_done(&f, tank);
            }
            let traffic = Traffic {
                me,
                others: vec![rival(1, ms, 600, pits[0]), rival(2, ms, -1_000, pits[1])],
                length: 5_000.0,
            };
            if let Some(range) = range {
                let gone = traffic.others[0].laps as f32 + traffic.others[0].pos;
                duel.supplies(vec![Supplies {
                    id: 1,
                    physics: Some(Physics {
                        fuel: 2.0 * (range - gone),
                        ..Physics::default()
                    }),
                    tyres: String::new(),
                }]);
            }
            for (id, values) in duel.frame(&f, Some(traffic), &stops) {
                let lap = me.laps + 1;
                out.push(format!("{lap} {id} {}", values.concat()).trim().to_string());
            }
        }
        out
    }

    #[test]
    fn conseille_l_undercut_quand_l_usure_suffit() {
        // Il faut 1,6 s de pneus neufs : 15 tours à 0,1 s, et le suivant. Prévu au tour 19.
        let said = drive(costs(100.0, 500.0), [None, None], 19, 18);
        assert_eq!(said, ["16 R24"]);
        // Bien trop tôt par rapport au plan, ou sans usure connue : rien.
        assert!(drive(costs(100.0, 500.0), [None, None], 28, 18).is_empty());
        assert!(drive(costs(0.0, 500.0), [None, None], 19, 18).is_empty());
    }

    #[test]
    fn pas_d_undercut_s_il_doit_rentrer_au_meme_tour() {
        let run = |range| drive_with(costs(100.0, 500.0), [None, None], 19, 17, Some(range));
        assert!(run(16.5).is_empty());
        assert_eq!(run(25.5), ["16 R24"]);
    }

    #[test]
    fn dit_s_il_faut_rester_quand_il_s_arrete() {
        // Des pneus très lents à froid : rester un tour de plus suffit.
        let said = drive(costs(20.0, 3_000.0), [Some(5), None], 8, 6);
        assert_eq!(said, ["6 R30", "6 R25 1 tour"]);
        // Des pneus qui s'usent vite : il faut rentrer aussi.
        let said = drive(costs(200.0, 500.0), [Some(5), None], 8, 6);
        assert!(said.contains(&"6 R26".to_string()), "{said:?}");
    }

    #[test]
    fn previent_quand_celui_de_derriere_s_arrete() {
        let said = drive(costs(300.0, 0.0), [None, Some(5)], 8, 6);
        assert!(said.contains(&"6 R28".to_string()), "{said:?}");
    }
}
