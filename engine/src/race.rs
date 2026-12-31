//! La course en cours : les écarts, les arrêts et le rythme de chaque voiture.

use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use stintlab_core::{Frame, Rival, Traffic};

/// Repères sur le tour, où l'on compare les heures de passage.
const MARKS: f32 = 100.0;
/// Deux tours et un peu.
const KEPT_MARKS: usize = 220;
/// Temps laissé au jeu pour donner le chrono du tour qui vient de finir, en ms.
const SETTLED: u64 = 500;
/// Tours récents qui font le rythme.
const RECENT: usize = 3;
/// Sans nouvelles des autres voitures depuis ce temps, on ne montre plus rien.
const BLIND: u64 = 2_000;
/// Un trou plus long entre deux images n'est pas du temps de course, en ms.
const HOLE: i32 = 5_000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CarView {
    pub id: u32,
    pub place: u32,
    /// Avance sur le joueur en ms, négative si elle est derrière. `None` au-delà
    /// de deux tours.
    pub gap_ms: Option<i32>,
    /// Tours d'avance entiers, négatif si elle en a de retard.
    pub laps_ahead: i32,
    /// Tours faits depuis son dernier arrêt. `None` si on ne l'a pas suivie
    /// depuis son départ.
    pub age: Option<u32>,
    pub stops: u32,
    /// Moyenne de ses derniers tours sans arrêt.
    pub pace_ms: Option<i32>,
    pub in_pit: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct RaceView {
    pub laps: u32,
    /// Temps de course écoulé, en ms. `None` si le départ a été manqué.
    pub ms: Option<u64>,
    pub age: Option<u32>,
    pub stops: u32,
    pub pace_ms: Option<i32>,
    /// Longueur annoncée par le jeu, 0 si la course n'est pas en tours.
    pub race_laps: u32,
    /// Les autres sont visibles : il faut le module du jeu.
    pub seeing: bool,
    /// Dans l'ordre de la course.
    pub cars: Vec<CarView>,
}

#[derive(Debug, Default)]
struct Track {
    laps: u32,
    /// Tours parcourus, partie entamée comprise.
    progress: Option<f32>,
    /// Heure de passage à chaque repère.
    passed: VecDeque<(i32, u64)>,
    last_ms: i32,
    /// Fin de tour dont le chrono n'est pas encore lu.
    closed: Option<u64>,
    /// Le tour en cours, puis celui qui vient de finir, sont passés aux stands.
    pitted: bool,
    dirty: bool,
    times: VecDeque<i32>,
    stops: u32,
    /// Tour du dernier arrêt, ou du départ.
    since: Option<u32>,
    in_pit: bool,
    seen_at: u64,
}

impl Track {
    fn follow(&mut self, now: u64, car: &Rival) {
        self.seen_at = now;
        let progress = self.place(car);
        if self.progress.is_some_and(|p| (p - progress).abs() > 0.5) {
            self.passed.clear();
        }
        if self.progress.is_none() && car.laps == 0 {
            self.since = Some(0);
            // Le premier tour part arrêté : il ne dit rien du rythme.
            self.pitted = true;
        }
        self.progress = Some(progress);
        let mark = (progress * MARKS).floor() as i32;
        if self.passed.back().is_none_or(|(m, _)| mark > *m) {
            self.passed.push_back((mark, now));
            if self.passed.len() > KEPT_MARKS {
                self.passed.pop_front();
            }
        }
        if car.laps > self.laps {
            self.dirty = self.pitted;
            self.pitted = false;
            // Des tours sautés ne se chronomètrent pas.
            self.closed = (car.laps == self.laps + 1).then_some(now);
        }
        self.laps = car.laps;
        self.last_ms = car.last_ms;
        if self.closed.is_some_and(|at| now >= at + SETTLED) {
            self.closed = None;
            if !self.dirty && self.last_ms > 0 {
                self.times.push_back(self.last_ms);
                if self.times.len() > RECENT {
                    self.times.pop_front();
                }
            }
        }
        if car.in_pit {
            self.pitted = true;
            // Avant la fin du premier tour, c'est la sortie du garage.
            if !self.in_pit && car.laps + u32::from(car.pos > 0.5) > 0 {
                self.stops += 1;
                self.times.clear();
            }
            // La ligne peut se trouver avant ou après le stand.
            if car.laps > 0 || self.stops > 0 {
                self.since = Some(car.laps);
            }
        }
        self.in_pit = car.in_pit;
    }

    /// Près de la ligne, le compteur de tours et la position ne changent pas au
    /// même instant : on garde ce qui prolonge le mouvement.
    fn place(&self, car: &Rival) -> f32 {
        let here = car.laps as f32 + car.pos;
        match self.progress {
            Some(before) if !(0.1..0.9).contains(&car.pos) => [here - 1.0, here, here + 1.0]
                .into_iter()
                .min_by(|a, b| (a - before).abs().total_cmp(&(b - before).abs()))
                .unwrap_or(here),
            // Sur la grille, elle n'a pas encore franchi la ligne.
            None if car.laps == 0 && car.pos > 0.5 => here - 1.0,
            _ => here,
        }
    }

    /// Heure de passage au repère, ou au premier vu juste après.
    fn at(&self, mark: i32) -> Option<u64> {
        let i = self.passed.partition_point(|(m, _)| *m < mark);
        let (found, at) = *self.passed.get(i)?;
        (found - mark <= 2 && self.passed.front()?.0 <= mark).then_some(at)
    }

    fn age(&self) -> Option<u32> {
        self.since.map(|s| self.laps.saturating_sub(s))
    }

    fn pace(&self) -> Option<i32> {
        let n = self.times.len() as i32;
        (n >= 2).then(|| self.times.iter().sum::<i32>() / n)
    }
}

#[derive(Debug, Default)]
pub struct Race {
    /// Temps de course vu, tiré du chrono du jeu : une pause ne compte pas.
    now: u64,
    clock: Option<i32>,
    whole: bool,
    me: Track,
    cars: HashMap<u32, Track>,
    race_laps: u32,
}

impl Race {
    pub fn frame(&mut self, f: &Frame, traffic: Option<Traffic>) {
        if f.completed_laps < self.me.laps {
            // La séance recommence.
            *self = Race::default();
        }
        match self.clock.replace(f.current_ms) {
            Some(before) => {
                let step = match f.current_ms >= before {
                    true => f.current_ms - before,
                    // Un nouveau tour repart de zéro.
                    false => f.current_ms,
                };
                self.now += if (0..HOLE).contains(&step) {
                    step as u64
                } else {
                    0
                };
            }
            None => self.whole = f.completed_laps == 0 && f.current_ms < HOLE,
        }
        self.race_laps = if f.timed_race { 0 } else { f.race_laps };
        let me = Rival {
            pos: f.pos,
            laps: f.completed_laps,
            last_ms: f.last_ms,
            in_pit: f.in_pit,
            ..Rival::default()
        };
        self.me.follow(self.now, &me);
        for car in traffic.iter().flat_map(|t| &t.others) {
            self.cars.entry(car.id).or_default().follow(self.now, car);
        }
    }

    pub fn view(&self) -> RaceView {
        let mine = self.me.progress.unwrap_or(0.0);
        let mut cars: Vec<(f32, CarView)> = self
            .cars
            .iter()
            .filter(|(_, c)| self.now <= c.seen_at + BLIND)
            .filter_map(|(id, c)| {
                let progress = c.progress?;
                let laps_ahead = (progress - mine) as i32;
                // Au même endroit du circuit : une voiture juste devant ou juste
                // derrière n'a pas franchi la ligne au même instant que moi.
                let shift = match laps_ahead {
                    0 => (self.me.laps as i32 - c.laps as i32).clamp(-1, 1),
                    _ => 0,
                };
                let view = CarView {
                    id: *id,
                    place: 0,
                    gap_ms: self.gap(c),
                    laps_ahead,
                    age: c.age().map(|a| a.saturating_add_signed(shift)),
                    stops: c.stops,
                    pace_ms: c.pace(),
                    in_pit: c.in_pit,
                };
                Some((progress, view))
            })
            .collect();
        cars.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (i, (progress, car)) in cars.iter_mut().enumerate() {
            car.place = i as u32 + 1 + u32::from(*progress < mine);
        }
        RaceView {
            laps: self.me.laps,
            ms: self.whole.then_some(self.now),
            age: self.me.age(),
            stops: self.me.stops,
            pace_ms: self.me.pace(),
            race_laps: self.race_laps,
            seeing: !cars.is_empty(),
            cars: cars.into_iter().map(|(_, c)| c).collect(),
        }
    }

    /// Différence entre les heures de passage des deux voitures au même endroit.
    fn gap(&self, car: &Track) -> Option<i32> {
        let mark = car.passed.back()?.0.min(self.me.passed.back()?.0);
        Some(self.me.at(mark)? as i32 - car.at(mark)? as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAP: i32 = 60_000;

    /// Une voiture qui roule à temps constant, avec `offset` ms d'avance.
    fn car(id: u32, ms: i32, offset: i32, stop: Option<u32>) -> Rival {
        let at = (ms + offset).max(0);
        let (laps, pos) = ((at / LAP) as u32, (at % LAP) as f32 / LAP as f32);
        Rival {
            id,
            laps,
            pos,
            last_ms: if laps > 0 { LAP + id as i32 * 100 } else { 0 },
            in_pit: stop
                .is_some_and(|s| (laps + 1 == s && pos > 0.95) || (laps == s && pos < 0.05)),
            ..Rival::default()
        }
    }

    fn drive(until: i32, my_stop: Option<u32>, start: i32) -> Race {
        let mut race = Race::default();
        for ms in (start..until).step_by(50) {
            let me = car(0, ms, 0, my_stop);
            let f = Frame {
                completed_laps: me.laps,
                current_ms: ms % LAP,
                last_ms: me.last_ms,
                pos: me.pos,
                in_pit: me.in_pit,
                race_laps: 20,
                ..Frame::default()
            };
            let others = vec![car(1, ms, 3_000, Some(4)), car(2, ms, -2_000, None)];
            race.frame(
                &f,
                Some(Traffic {
                    me,
                    others,
                    length: 5_000.0,
                }),
            );
        }
        race
    }

    #[test]
    fn mesure_les_ecarts_et_les_places() {
        let v = drive(5 * LAP + 30_000, None, 0).view();
        assert_eq!((v.laps, v.race_laps, v.stops, v.age), (5, 20, 0, Some(5)));
        assert_eq!(v.pace_ms, Some(LAP));
        assert!(v.ms.unwrap().abs_diff(330_000) < 1_000);
        let [first, last] = &v.cars[..] else {
            panic!("deux voitures")
        };
        assert_eq!((first.id, first.place, last.id, last.place), (1, 1, 2, 3));
        let gaps = [first, last].map(|c| c.gap_ms.unwrap());
        assert!(
            (gaps[0] - 3_000).abs() < 100 && (gaps[1] + 2_000).abs() < 100,
            "{gaps:?}"
        );
        assert_eq!((first.stops, first.age), (1, Some(1)));
        // Un seul tour depuis son arrêt : son rythme n'est pas connu.
        assert_eq!((first.pace_ms, last.pace_ms), (None, Some(LAP + 200)));
    }

    #[test]
    fn compte_mes_arrets() {
        let v = drive(6 * LAP + 30_000, Some(3), 0).view();
        assert_eq!((v.stops, v.age, v.pace_ms), (1, Some(3), Some(LAP)));
    }

    #[test]
    fn une_course_prise_en_route_garde_ses_inconnues() {
        let v = drive(6 * LAP + 30_000, None, 3 * LAP - 10_000).view();
        assert_eq!((v.age, v.ms), (None, None));
        let ages: Vec<_> = v.cars.iter().map(|c| c.age).collect();
        assert_eq!(ages, [Some(2), None], "seul l'arrêt vu compte");
    }

    #[test]
    fn repart_de_zero_avec_une_nouvelle_seance() {
        let mut race = drive(3 * LAP, None, 0);
        race.frame(&Frame::default(), None);
        let v = race.view();
        assert_eq!((v.laps, v.ms, v.seeing), (0, Some(0), false));
    }
}
