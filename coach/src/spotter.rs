//! Le spotter : qui est à côté, devant et derrière. Un silence ne veut jamais
//! dire que la place est libre.

use crate::words::{count, gap, lap_time};
use crate::{Line, Phrase};
use std::collections::{HashMap, VecDeque};
use stintlab_core::{Rival, Traffic};

/// Deux voitures se recouvrent quand leurs centres sont plus proches que ça
/// dans le sens de la marche, en mètres. Le second seuil évite d'hésiter.
const OVERLAP: (f32, f32) = (4.8, 5.8);
/// Écart de côté, en mètres : plus près elle est devant ou derrière, plus loin
/// elle ne gêne pas.
const ASIDE: std::ops::Range<f32> = 0.9..8.0;
/// Au-delà, elle roule sur un pont ou en dessous, en mètres.
const HEIGHT: f32 = 3.0;
/// En dessous, en km/h, le joueur manœuvre et n'a pas besoin d'aide.
const ROLLING: f32 = 30.0;
/// Il faut la voir à côté deux fois de suite, puis plus du tout depuis 0,5 s.
const SEEN: u32 = 2;
const CLEAR: u64 = 500;
/// « Toujours à gauche » : la première fois, puis les suivantes, en ms.
const STILL: (u64, u64) = (3_000, 6_000);
/// Sans nouvelles des autres voitures depuis ce temps, il ne voit plus rien.
const BLIND: u64 = 1_000;
/// Distance parcourue pour connaître le sens de la marche, en mètres.
const HEADING: f32 = 2.0;

/// Repères sur le tour, où l'on compare les heures de passage.
const MARKS: f32 = 100.0;
const KEPT_MARKS: usize = 220;
/// Un écart qui bouge moins que ça n'est pas une tendance, en ms par tour.
const TREND: i32 = 100;
/// Au-delà, l'autre voiture n'intéresse pas le pilote, en ms.
const NEAR: i32 = 10_000;
const FAR: i32 = 30_000;
/// Juste derrière, et à portée devant : quand le dire, et quand le redire.
const TAIL: (i32, i32) = (500, 1_000);
const REACH: (i32, i32) = (1_000, 1_500);
/// Une même voiture n'est pas signalée deux fois en moins de ça, en ms.
const REST: u64 = 60_000;
/// Ce qui reste à dire une fois par tour attend ce temps après la ligne.
const AFTER_LINE: f32 = 0.02;
/// Le rythme des autres intéresse seulement de temps en temps, en tours.
const PACE_REST: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

impl Side {
    fn name(self) -> String {
        match self {
            Side::Left => "gauche".into(),
            Side::Right => "droite".into(),
        }
    }
}

/// Le sens de la marche, tiré du déplacement.
#[derive(Debug, Clone, Copy, Default)]
struct Course {
    from: Option<[f32; 3]>,
    way: Option<(f32, f32)>,
}

impl Course {
    fn follow(&mut self, at: [f32; 3]) {
        let Some(from) = self.from else {
            self.from = Some(at);
            return;
        };
        let (x, z) = (at[0] - from[0], at[2] - from[2]);
        let run = x.hypot(z);
        if run >= HEADING {
            // Un saut n'est pas un déplacement : retour au stand, par exemple.
            self.way = (run < 30.0).then_some((x / run, z / run));
            self.from = Some(at);
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Beside {
    side: Side,
    seen: u32,
    /// Dernière fois qu'elle était à côté.
    at: u64,
}

/// Ce qu'on retient d'une voiture.
#[derive(Debug, Default)]
struct Track {
    course: Course,
    /// Tours parcourus, partie entamée comprise.
    progress: Option<f32>,
    /// Heure de passage à chaque repère.
    passed: VecDeque<(i32, u64)>,
    beside: Option<Beside>,
    in_pit: bool,
    /// Presque arrêtée, ou trop lente, depuis.
    stopped: Option<u64>,
    slow: Option<u64>,
    warned: Option<u64>,
    lapped: Option<u64>,
    seen_at: u64,
}

impl Track {
    fn follow(&mut self, now: u64, car: &Rival) {
        self.course.follow(car.world);
        self.seen_at = now;
        // Près de la ligne, le compteur de tours et la position ne changent pas
        // au même instant : on garde ce qui prolonge le mouvement.
        let laps = car.laps as f32;
        let near_line = !(0.1..0.9).contains(&car.pos);
        let progress = match self.progress.filter(|_| near_line) {
            Some(before) => [laps - 1.0, laps, laps + 1.0]
                .map(|l| l + car.pos)
                .into_iter()
                .min_by(|a, b| (a - before).abs().total_cmp(&(b - before).abs()))
                .unwrap_or(laps + car.pos),
            // Sur la grille, il n'a pas encore franchi la ligne.
            None if car.laps == 0 && car.pos > 0.9 => car.pos - 1.0,
            None => laps + car.pos,
        };
        if self.progress.is_some_and(|p| (p - progress).abs() > 0.5) {
            self.passed.clear();
        }
        self.progress = Some(progress);
        let mark = (progress * MARKS).floor() as i32;
        if self.passed.back().is_none_or(|(m, _)| mark > *m) {
            self.passed.push_back((mark, now));
            if self.passed.len() > KEPT_MARKS {
                self.passed.pop_front();
            }
        }
    }

    /// Heure de passage au repère, ou au premier vu juste après.
    fn at(&self, mark: i32) -> Option<u64> {
        let i = self.passed.partition_point(|(m, _)| *m < mark);
        let (found, at) = *self.passed.get(i)?;
        (found - mark <= 2 && self.passed.front()?.0 <= mark).then_some(at)
    }
}

/// Une voiture voisine au classement, et l'écart à chaque tour.
#[derive(Debug, Default)]
struct Duel {
    id: Option<u32>,
    gaps: Vec<i32>,
    told: Option<i32>,
    /// Déjà signalée à portée.
    close: bool,
}

impl Duel {
    fn meet(&mut self, id: Option<u32>) {
        if self.id != id {
            *self = Duel {
                id,
                ..Duel::default()
            };
        }
    }

    /// Vrai une fois quand l'écart passe sous le premier seuil.
    fn enters(&mut self, gap: i32, (near, away): (i32, i32)) -> bool {
        if gap > away {
            self.close = false;
        }
        gap < near && !std::mem::replace(&mut self.close, true)
    }

    /// Ce que l'écart a perdu par tour sur les deux derniers, s'il baisse ou
    /// s'il monte à chaque fois.
    fn trend(&self) -> Option<i32> {
        let [.., a, b, c] = self.gaps[..] else {
            return None;
        };
        let (first, second) = (a - b, b - c);
        let steady = first.abs() >= TREND && second.abs() >= TREND;
        (steady && first.signum() == second.signum()).then_some((first + second) / 2)
    }

    fn news(&mut self, gap: i32) -> bool {
        let new = gap < FAR && self.told.is_none_or(|t| (t - gap).abs() >= 3 * TREND);
        if new {
            self.told = Some(gap);
        }
        new
    }
}

/// Ce que le spotter veut dire.
#[derive(Debug, Default)]
pub struct Heard {
    /// Tout de suite, quitte à couper une autre phrase.
    pub now: Option<Phrase>,
    /// Quand il y aura de la place.
    pub later: Vec<Phrase>,
}

#[derive(Debug, Default)]
pub struct Spotter {
    now: u64,
    me: Track,
    cars: HashMap<u32, Track>,
    /// Dernières nouvelles, `None` tant que le module n'a rien donné.
    news: Option<u64>,
    /// Voitures annoncées à gauche et à droite.
    told: (usize, usize),
    /// Prochain « toujours à gauche ».
    still: u64,
    /// Vitesse du joueur à chaque endroit du tour, sur son passage le plus vite.
    pace: Vec<f32>,
    ahead: Duel,
    behind: Duel,
    lap: Option<i32>,
    pace_told: Option<i32>,
    /// Écarts devant et derrière, en ms.
    gaps: Option<(Option<i32>, Option<i32>)>,
}

impl Spotter {
    /// Une voiture est à côté : ce n'est pas le moment de parler d'autre chose.
    pub fn busy(&self) -> bool {
        self.told != (0, 0)
    }

    pub fn gaps(&self) -> Option<(Option<i32>, Option<i32>)> {
        self.gaps
    }

    /// Le jeu est en pause : le temps passé ne compte pas.
    pub fn pause(&mut self, now: u64) {
        if self.news.is_some() {
            self.news = Some(now);
        }
    }

    pub fn frame(&mut self, now: u64, traffic: Option<Traffic>, racing: bool) -> Heard {
        self.now = now;
        let Some(t) = traffic else {
            return self.blind();
        };
        self.news = Some(now);
        let back = |p: f32| t.me.laps as f32 + t.me.pos + 1.5 < p;
        if self.me.progress.is_some_and(back) {
            // La séance recommence.
            *self = Spotter {
                now,
                news: self.news,
                pace: std::mem::take(&mut self.pace),
                ..Spotter::default()
            };
        }
        self.me.follow(now, &t.me);
        for car in &t.others {
            self.cars.entry(car.id).or_default().follow(now, car);
        }
        self.learn(&t.me);
        let mut heard = Heard {
            now: self.sides(&t),
            later: Vec::new(),
        };
        let danger = self.danger(&t);
        if heard.now.is_none() && !self.busy() {
            heard.now = danger;
        }
        if racing {
            heard.later = self.race(&t);
        }
        for car in &t.others {
            if let Some(track) = self.cars.get_mut(&car.id) {
                track.in_pit = car.in_pit;
            }
        }
        self.me.in_pit = t.me.in_pit;
        heard
    }

    fn blind(&mut self) -> Heard {
        let lost = self.news.is_some_and(|at| self.now > at + BLIND);
        if !lost {
            return Heard::default();
        }
        let (now, pace) = (self.now, std::mem::take(&mut self.pace));
        *self = Spotter {
            now,
            pace,
            ..Spotter::default()
        };
        Heard {
            now: Some(("G24", vec![])),
            later: Vec::new(),
        }
    }

    fn learn(&mut self, me: &Rival) {
        if self.pace.is_empty() {
            self.pace = vec![0.0; MARKS as usize + 1];
        }
        let place = &mut self.pace[(me.pos * MARKS) as usize];
        *place = place.max(me.speed);
    }

    /// Place de l'autre voiture : mètres devant, puis mètres à droite. Dans le
    /// jeu, x va vers la droite de la carte et z vers le bas.
    fn seat(&self, me: &Rival, car: &Rival) -> Option<(f32, f32)> {
        let (dx, dz) = self.me.course.way?;
        let (x, z) = (car.world[0] - me.world[0], car.world[2] - me.world[2]);
        Some((x * dx + z * dz, z * dx - x * dz))
    }

    fn sides(&mut self, t: &Traffic) -> Option<Phrase> {
        let me = &t.me;
        if me.speed < ROLLING || me.in_pit {
            self.cars.values_mut().for_each(|c| c.beside = None);
            self.told = (0, 0);
            return None;
        }
        for car in &t.others {
            let seat = self.seat(me, car);
            let way = self.me.course.way;
            let Some(track) = self.cars.get_mut(&car.id) else {
                continue;
            };
            // Une voiture d'une autre portion du circuit roule dans un autre
            // sens ; une voiture arrêtée est dépassée avant qu'on ait fini de
            // le dire.
            let together = match (way, track.course.way) {
                (Some(a), Some(b)) => a.0 * b.0 + a.1 * b.1 > 0.5,
                _ => false,
            } && car.speed > me.speed / 2.0
                && !car.in_pit
                && (car.world[1] - me.world[1]).abs() < HEIGHT;
            let reach = match track.beside {
                Some(_) => OVERLAP.1,
                None => OVERLAP.0,
            };
            let side = seat
                .filter(|(along, aside)| {
                    together && along.abs() < reach && ASIDE.contains(&aside.abs())
                })
                .map(|(_, aside)| match aside < 0.0 {
                    true => Side::Left,
                    false => Side::Right,
                });
            match (side, &mut track.beside) {
                (Some(side), Some(b)) => {
                    (b.side, b.at, b.seen) = (side, self.now, b.seen + 1);
                }
                (Some(side), None) => {
                    track.beside = Some(Beside {
                        side,
                        seen: 1,
                        at: self.now,
                    });
                }
                (None, Some(b)) if b.seen < SEEN => track.beside = None,
                _ => {}
            }
        }
        let now = self.now;
        for track in self.cars.values_mut() {
            if track.beside.is_some_and(|b| now >= b.at + CLEAR) {
                track.beside = None;
            }
        }
        let on = |side| {
            let there = |c: &&Track| c.beside.is_some_and(|b| b.side == side && b.seen >= SEEN);
            self.cars.values().filter(there).count()
        };
        let sides = (on(Side::Left), on(Side::Right));
        let before = std::mem::replace(&mut self.told, sides);
        let one = |side: Side| vec![side.name()];
        let call = match (before, sides) {
            (a, b) if a == b => {
                if sides == (0, 0) || now < self.still {
                    return None;
                }
                self.still = now + STILL.1;
                return Some(match sides {
                    (_, 0) => ("G5", one(Side::Left)),
                    (0, _) => ("G5", one(Side::Right)),
                    _ => ("G3", vec![]),
                });
            }
            (_, (0, 0)) => ("G7", vec![]),
            ((0, _), (1.., 1..)) | ((_, 0), (1.., 1..)) => ("G3", vec![]),
            // Passée derrière lui d'un côté à l'autre.
            ((1.., 0), (0, 1..)) => ("G2", vec![]),
            ((0, 1..), (1.., 0)) => ("G1", vec![]),
            ((1.., _), (0, _)) => ("G6", one(Side::Left)),
            ((_, 1..), (_, 0)) => ("G6", one(Side::Right)),
            ((a, _), (b, 0)) if b > a && b > 1 => ("G4", one(Side::Left)),
            ((_, a), (0, b)) if b > a && b > 1 => ("G4", one(Side::Right)),
            ((0, _), (_, 0)) => ("G1", vec![]),
            ((_, 0), (0, _)) => ("G2", vec![]),
            // Une voiture de moins ou de plus d'un côté déjà occupé.
            _ => return None,
        };
        self.still = now + STILL.0;
        Some(call)
    }

    /// Une voiture arrêtée, lente, ou qui sort des stands juste devant.
    fn danger(&mut self, t: &Traffic) -> Option<Phrase> {
        let (now, me) = (self.now, &t.me);
        let mut out = None;
        for car in &t.others {
            let Some(track) = self.cars.get_mut(&car.id) else {
                continue;
            };
            let usual = self.pace[(car.pos * MARKS) as usize];
            let hold = |since: &mut Option<u64>, on: bool, ms: u64| {
                if !on {
                    *since = None;
                }
                on && now >= *since.get_or_insert(now) + ms
            };
            let stopped = hold(&mut track.stopped, car.speed < 10.0, 1_000);
            let slow = usual > 80.0 && car.speed < usual / 2.0;
            let slow = hold(&mut track.slow, slow, 1_500);
            let left_pit = track.in_pit && !car.in_pit && car.speed > ROLLING;
            let ahead = (car.pos - me.pos).rem_euclid(1.0) * t.length;
            let rested = track.warned.is_none_or(|at| now > at + REST);
            if me.in_pit || car.in_pit || me.speed < 60.0 || ahead <= 0.0 || !rested {
                continue;
            }
            let closing = me.speed > car.speed + 40.0;
            let id = match () {
                () if stopped && ahead < 300.0 => "G8",
                () if left_pit && ahead < 200.0 => "G10",
                () if slow && closing && ahead < 250.0 => "G9",
                () => continue,
            };
            track.warned = Some(now);
            out.get_or_insert((id, vec![]));
        }
        out
    }

    /// Les écarts et les adversaires directs.
    fn race(&mut self, t: &Traffic) -> Vec<Phrase> {
        let mut out = Vec::new();
        self.gaps = None;
        let Some(mine) = self.me.progress.filter(|p| *p >= 1.0 && !t.me.in_pit) else {
            return out;
        };
        let progress = |c: &Rival| self.cars.get(&c.id).and_then(|c| c.progress);
        // Au stand, ou déjà rentré : ce n'est plus un adversaire en piste.
        let on_track = || t.others.iter().filter(|c| !c.in_pit);
        for (id, duel) in [("G19", &self.ahead), ("G20", &self.behind)] {
            // À l'arrêt, il a quitté la piste par le menu : il abandonne.
            let gone = |c: &&Rival| c.in_pit && c.speed > ROLLING && Some(c.id) == duel.id;
            let entered = |c: &Rival| self.cars.get(&c.id).is_some_and(|c| !c.in_pit);
            if t.others.iter().find(gone).is_some_and(entered) {
                out.push((id, vec![]));
            }
        }
        let ahead = on_track()
            .filter_map(|c| Some((c, progress(c)?)))
            .filter(|(_, p)| *p > mine)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(c, _)| *c);
        let behind = on_track()
            .filter_map(|c| Some((c, progress(c)?)))
            .filter(|(_, p)| *p <= mine)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(c, _)| *c);
        self.ahead.meet(ahead.map(|c| c.id));
        self.behind.meet(behind.map(|c| c.id));

        let gap_ahead = ahead.and_then(|c| {
            let mark = (mine * MARKS).floor() as i32;
            let there = self.cars.get(&c.id)?.at(mark)?;
            Some(self.me.at(mark)?.saturating_sub(there) as i32)
        });
        let gap_behind = behind.and_then(|c| {
            let track = self.cars.get(&c.id)?;
            let mark = (track.progress? * MARKS).floor() as i32;
            Some(track.at(mark)?.saturating_sub(self.me.at(mark)?) as i32)
        });
        self.gaps = Some((gap_ahead, gap_behind));
        if gap_behind.is_some_and(|g| self.behind.enters(g, TAIL)) {
            out.push(("G11", vec![]));
        }
        if gap_ahead.is_some_and(|g| self.ahead.enters(g, REACH)) {
            out.push(("G18", vec![]));
        }
        self.laps_apart(t, mine, &mut out);

        let lap = mine.floor() as i32;
        if self.lap.is_none_or(|l| l < lap) && mine.fract() >= AFTER_LINE {
            // En plein tour, on attend la prochaine ligne.
            let crossed = self.lap.is_some() || mine.fract() < 0.1;
            self.lap = Some(lap);
            if crossed {
                self.lap_done(t, lap, ahead.zip(gap_ahead), gap_behind, &mut out);
            }
        }
        out
    }

    /// Un retardataire devant, ou le leader qui arrive derrière.
    fn laps_apart(&mut self, t: &Traffic, mine: f32, out: &mut Vec<Phrase>) {
        const SOON: f32 = 2.0;
        let now = self.now;
        let here = self.cars.values().filter(|c| c.seen_at == now);
        let first = here.filter_map(|c| c.progress).fold(mine, f32::max);
        for car in t.others.iter().filter(|c| !c.in_pit) {
            let Some(track) = self.cars.get_mut(&car.id) else {
                continue;
            };
            let Some(theirs) = track.progress else {
                continue;
            };
            let apart = |d: f32, speed: f32| d * t.length / (speed.max(1.0) / 3.6);
            let ahead = apart((car.pos - t.me.pos).rem_euclid(1.0), t.me.speed);
            let behind = apart((t.me.pos - car.pos).rem_euclid(1.0), car.speed);
            let known = t.length > 0.0 && t.me.speed > 60.0 && car.speed > ROLLING;
            let id = match () {
                () if known && mine - theirs > 0.5 && ahead < SOON => "G21",
                () if known && theirs - mine > 0.5 && theirs >= first && behind < SOON => "G22",
                () => continue,
            };
            if track.lapped.is_none_or(|at| now > at + REST) {
                out.push((id, vec![]));
            }
            // Tant qu'elle reste là, elle est déjà annoncée.
            track.lapped = Some(now);
        }
    }

    /// Le point après chaque passage sur la ligne.
    fn lap_done(
        &mut self,
        t: &Traffic,
        lap: i32,
        ahead: Option<(Rival, i32)>,
        behind: Option<i32>,
        out: &mut Vec<Phrase>,
    ) {
        if let Some(g) = behind {
            self.behind.gaps.push(g);
            let news = self.behind.news(g);
            match self.behind.trend().filter(|_| g < NEAR) {
                Some(by) if by > 0 => out.push(("G12", vec![gap(by)])),
                Some(_) => out.push(("G17", vec![])),
                None if news => out.push(("G16", vec![gap(g)])),
                None => {}
            }
        }
        let Some((car, g)) = ahead else {
            return;
        };
        self.ahead.gaps.push(g);
        let news = self.ahead.news(g);
        match self.ahead.trend().filter(|by| *by > 0 && g < FAR) {
            Some(by) => {
                out.push(("G13", vec![gap(by)]));
                let laps = (g + by - 1) / by;
                if (2..=10).contains(&laps) {
                    out.push(("G14", vec![count(laps, "tour", "tours")]));
                }
            }
            None if news => out.push(("G15", vec![gap(g)])),
            None => {}
        }
        let faster = t.me.last_ms - car.last_ms;
        let timed = t.me.last_ms > 0 && car.last_ms > 0 && faster.abs() >= TREND;
        if timed && g < NEAR && self.pace_told.is_none_or(|at| lap >= at + PACE_REST) {
            self.pace_told = Some(lap);
            let word = if faster > 0 {
                "plus vite"
            } else {
                "moins vite"
            };
            let values = vec![lap_time(car.last_ms), gap(faster), word.into()];
            out.push(("G23", values));
        }
    }
}

/// Les phrases qui partent sans attendre : la voix les calcule une fois pour
/// toutes.
pub fn calls() -> Vec<String> {
    let line = |id: &str, value: &str| Line::find(id).map(|l| l.fill(0, &[value]));
    let sided = ["G4", "G5", "G6"]
        .into_iter()
        .flat_map(|id| ["gauche", "droite"].map(|side| line(id, side)));
    let alone = ["G1", "G2", "G3", "G7", "G8", "G9", "G10", "G24"].map(|id| line(id, ""));
    alone.into_iter().chain(sided).flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const LENGTH: f32 = 4_000.0;

    /// Un circuit rond parcouru dans le sens des aiguilles d'une montre : la
    /// droite est toujours du côté du centre.
    fn car(id: u32, progress: f32, right: f32, speed: f32) -> Rival {
        let turn = progress.rem_euclid(1.0) * TAU;
        let radius = LENGTH / TAU - right;
        Rival {
            id,
            world: [radius * turn.cos(), 0.0, radius * turn.sin()],
            speed,
            pos: progress.rem_euclid(1.0),
            laps: progress.floor().max(0.0) as u32,
            last_ms: 0,
            in_pit: false,
        }
    }

    struct Race {
        spotter: Spotter,
        now: u64,
        /// Progression du joueur, qui roule à 180 km/h.
        me: f32,
        racing: bool,
    }

    impl Race {
        fn new(me: f32, racing: bool) -> Self {
            Race {
                spotter: Spotter::default(),
                now: 1_000,
                me,
                racing,
            }
        }

        /// Roule pendant `ms`. `others` reçoit la progression du joueur et le
        /// temps écoulé.
        fn run(&mut self, ms: u64, others: impl Fn(f32, f32) -> Vec<Rival>) -> Vec<String> {
            let mut said = Vec::new();
            for t in (0..ms).step_by(30) {
                self.now += 30;
                self.me += 50.0 * 0.03 / LENGTH;
                let mut me = car(0, self.me, 0.0, 180.0);
                me.last_ms = 80_000;
                let t = Traffic {
                    me,
                    others: others(self.me, t as f32 / 1_000.0),
                    length: LENGTH,
                };
                let heard = self.spotter.frame(self.now, Some(t), self.racing);
                for (id, values) in heard.now.into_iter().chain(heard.later) {
                    said.push(format!("{id} {}", values.join(" ")).trim_end().to_string());
                }
            }
            said
        }
    }

    /// Place une voiture à tant de mètres devant et à droite.
    fn near(id: u32, me: f32, ahead: f32, right: f32) -> Rival {
        car(id, me + ahead / LENGTH, right, 180.0)
    }

    #[test]
    fn dit_de_quel_cote_puis_quand_c_est_libre() {
        let mut r = Race::new(0.3, false);
        // Elle remonte à gauche, reste, puis s'en va devant.
        let said = r.run(12_000, |me, t| {
            let ahead = match t {
                t if t < 2.0 => -20.0 + 10.0 * t,
                t if t < 8.0 => 0.0,
                t => (t - 8.0) * 10.0,
            };
            vec![near(1, me, ahead, -3.0)]
        });
        assert_eq!(said, ["G1", "G5 gauche", "G7"]);
        let said = r.run(1_000, |me, _| vec![near(1, me, 1.0, 3.0)]);
        assert_eq!(said, ["G2"]);
    }

    #[test]
    fn compte_les_voitures_de_chaque_cote() {
        let mut r = Race::new(0.3, false);
        let there = |id, right| move |me| near(id, me, 0.0, right);
        let (a, b, c) = (there(1, -3.0), there(2, 3.0), there(3, -6.0));
        assert_eq!(r.run(900, |me, _| vec![a(me)]), ["G1"]);
        assert_eq!(r.run(900, |me, _| vec![a(me), c(me)]), ["G4 gauche"]);
        assert_eq!(r.run(900, |me, _| vec![a(me), c(me), b(me)]), ["G3"]);
        assert_eq!(r.run(900, |me, _| vec![b(me)]), ["G6 gauche"]);
        assert_eq!(r.run(900, |_, _| vec![]), ["G7"]);
    }

    #[test]
    fn ne_confond_pas_avec_une_voiture_ailleurs() {
        let mut r = Race::new(0.3, false);
        let said = r.run(3_000, |me, _| {
            let mut bridge = near(1, me, 0.0, 3.0);
            bridge.world[1] = 6.0;
            // Même place, mais en sens inverse.
            let other = car(2, 0.64 - me, 3.0, 180.0);
            let mut pit = near(3, me, 0.0, 6.0);
            pit.in_pit = true;
            vec![
                bridge,
                other,
                pit,
                near(4, me, 9.0, 0.0),
                near(5, me, 0.0, 11.0),
            ]
        });
        assert!(said.is_empty(), "{said:?}");
    }

    #[test]
    fn previent_quand_il_ne_voit_plus_rien() {
        let mut r = Race::new(0.3, false);
        r.run(500, |me, _| vec![near(1, me, 0.0, 3.0)]);
        let mut blind = |ms| {
            (0..ms / 10)
                .filter_map(|_| {
                    r.now += 10;
                    r.spotter.frame(r.now, None, false).now
                })
                .collect::<Vec<_>>()
        };
        assert!(blind(900).is_empty());
        assert_eq!(blind(5_000), [("G24", vec![])], "une seule fois");
        assert!(!r.spotter.busy());
    }

    #[test]
    fn signale_les_voitures_arretees_lentes_ou_qui_sortent() {
        let mut r = Race::new(0.3, false);
        let stuck = r.me + 0.1;
        let said = r.run(9_000, |_, _| vec![car(1, stuck, 0.0, 0.0)]);
        assert_eq!(said, ["G8"]);

        // Il faut connaître le rythme normal à cet endroit : un tour d'abord.
        let mut r = Race::new(0.0, false);
        assert!(r.run(81_000, |_, _| vec![]).is_empty());
        let from = r.me + 0.05;
        let slow = |_, t: f32| vec![car(1, from + t * 15.0 / LENGTH, 0.0, 54.0)];
        assert_eq!(r.run(5_000, slow), ["G9"]);

        let out = |me: f32, t: f32| {
            let mut c = near(2, me, 100.0, 6.0);
            c.in_pit = t < 1.0;
            vec![c]
        };
        assert_eq!(r.run(3_000, out), ["G10"]);
    }

    #[test]
    fn suit_les_ecarts_en_course() {
        let mut r = Race::new(-0.01, true);
        // À 50 m/s : 100 m font 2 secondes. Devant, il perd 0,2 s par tour ;
        // derrière, l'autre revient de 0,3 s.
        let field = |me: f32, _: f32| {
            let laps = me.max(0.0);
            let mut a = near(1, me, 100.0 - 10.0 * laps, 0.0);
            a.last_ms = 80_200;
            let b = near(2, me, -120.0 + 15.0 * laps, 0.0);
            vec![a, b]
        };
        assert!(r.run(80_000, field).is_empty(), "rien au premier tour");
        let said = r.run(10_000, field);
        assert_eq!(
            said,
            [
                "G16 2 secondes 1",
                "G15 1 seconde 8",
                "G23 une 20, 2 2 dixièmes moins vite"
            ]
        );
        r.run(80_000, field);
        let said = r.run(80_000, field);
        assert_eq!(said[..2], ["G12 3 dixièmes", "G13 2 dixièmes"]);
        assert!(said[2].starts_with("G14 "), "{said:?}");
        let said = r.run(300_000, field);
        for id in ["G11", "G18"] {
            assert_eq!(said.iter().filter(|s| *s == id).count(), 1, "{said:?}");
        }
    }

    #[test]
    fn voit_les_retardataires_le_leader_et_les_arrets() {
        let mut r = Race::new(1.3, true);
        let said = r.run(6_000, |me, _| {
            let lapped = near(1, me - 1.0, 60.0, 0.0);
            let leader = near(2, me + 1.0, -60.0, 0.0);
            vec![lapped, leader]
        });
        assert_eq!(said, ["G21", "G22"]);

        let mut r = Race::new(1.3, true);
        let said = r.run(4_000, |me, t| {
            let (mut a, mut b) = (near(1, me, 200.0, 0.0), near(2, me, -200.0, 0.0));
            a.in_pit = t > 1.0;
            b.in_pit = t > 2.0;
            vec![a, b]
        });
        assert_eq!(said, ["G19", "G20"]);
    }

    #[test]
    fn calcule_d_avance_tout_ce_qui_presse() {
        let calls = calls();
        assert_eq!(calls.len(), 14);
        assert!(calls.contains(&"Deux à droite.".to_string()));
        assert!(calls.contains(&"C'est libre.".to_string()));
    }
}
