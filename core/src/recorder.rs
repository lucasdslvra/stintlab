use crate::{Frame, GameStatus, Lap, LapStatus, Sample, SessionKind, Weather};
use serde::Serialize;

pub const DEFAULT_TARGET_LAPS: u32 = 5;
/// Le tour de sortie des stands, puis un tour pour chauffer les pneus.
pub const DEFAULT_WARM_UP: u32 = 2;

/// Au-delà, le tour n'est plus valide. Assetto Corsa tolère deux roues dehors.
pub const MAX_TYRES_OUT: u32 = 2;
/// Un tour propre plus lent que le meilleur de cette marge est écarté.
const SLOW_LAP_FACTOR: f64 = 1.03;
/// Le jeu ne met pas toujours à jour le compteur de tours et le chrono dans la
/// même image : on lui laisse ce nombre d'images pour se mettre d'accord.
const CLOSING_FRAMES: u32 = 60;
/// Écart accepté entre le chrono officiel et le dernier temps observé.
const TIME_TOLERANCE_MS: i32 = 250;
/// Au-delà, le début du tour a été manqué.
const LAP_START_MS: i32 = 1_500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StintState {
    Running,
    Paused,
    Done,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LapView {
    pub number: u32,
    pub time_ms: i32,
    pub sectors: Vec<i32>,
    pub status: LapStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StintView {
    pub state: StintState,
    pub target: u32,
    /// Tours de chauffe prévus après une sortie des stands.
    pub warm_up: u32,
    pub valid: u32,
    pub laps: Vec<LapView>,
    pub best_ms: Option<i32>,
    /// Écart entre le meilleur et le moins bon tour valide.
    pub spread_ms: Option<i32>,
    pub fuel_start: Option<f32>,
    pub current_lap: u32,
    /// Temps des secteurs déjà bouclés dans le tour en cours.
    pub sectors: Vec<i32>,
    /// Écart au meilleur tour au même endroit du circuit.
    pub delta_ms: Option<i32>,
}

#[derive(Debug, Default)]
struct Current {
    samples: Vec<Sample>,
    sectors: Vec<i32>,
    split_sum: i32,
    sector: u32,
    missed_sector: bool,
    max_ms: i32,
    started_in_pit: bool,
    partial: bool,
    standing: bool,
    pitted: bool,
    off_track: bool,
    weather: Weather,
}

impl Current {
    fn start(f: &Frame) -> Self {
        Current {
            sector: f.sector,
            started_in_pit: f.in_pit,
            partial: f.current_ms > LAP_START_MS || f.sector != 0,
            standing: f.speed < 20.0,
            ..Default::default()
        }
    }

    fn push(&mut self, f: &Frame) {
        if f.sector != self.sector {
            if f.sector == self.sector + 1 {
                self.close_sector(f);
            } else if f.sector != 0 {
                self.missed_sector = true;
            }
            // Le retour à 0 est la fin du tour : le dernier secteur se déduit
            // du chrono officiel.
            self.sector = f.sector;
        }
        self.pitted |= f.in_pit;
        self.off_track |= f.tyres_out > MAX_TYRES_OUT;
        self.max_ms = self.max_ms.max(f.current_ms);
        self.weather = Weather {
            air_temp: f.air_temp,
            road_temp: f.road_temp,
            grip: f.grip,
            wind: f.wind_speed,
        };
        if self.samples.last().map(|s| s.time_ms) != Some(f.current_ms as f32) {
            self.samples.push(Sample::from(f));
        }
    }

    fn close_sector(&mut self, f: &Frame) {
        // Le temps donné par le jeu est exact, mais selon les cas c'est celui
        // du secteur ou le cumul. On garde celui qui colle à ce qu'on observe.
        let seen = f.current_ms - self.split_sum;
        let near = |v: i32| (v - seen).abs() <= TIME_TOLERANCE_MS;
        let time = if near(f.last_sector_ms) {
            f.last_sector_ms
        } else if near(f.last_sector_ms - self.split_sum) {
            f.last_sector_ms - self.split_sum
        } else {
            seen
        };
        self.split_sum += time;
        self.sectors.push(time);
    }

    fn finish(mut self, number: u32, time_ms: i32) -> Lap {
        let status = if self.partial {
            LapStatus::Partial
        } else if self.started_in_pit {
            LapStatus::OutLap
        } else if self.pitted {
            LapStatus::InLap
        } else if self.off_track {
            LapStatus::OffTrack
        } else if self.standing {
            LapStatus::StandingStart
        } else {
            LapStatus::Valid
        };
        let last = time_ms - self.split_sum;
        if self.partial || self.missed_sector || self.sectors.is_empty() || last <= 0 {
            self.sectors.clear();
        } else {
            self.sectors.push(last);
        }
        Lap {
            number,
            time_ms,
            sectors: self.sectors,
            status,
            weather: self.weather,
            samples: self.samples,
        }
    }
}

#[derive(Debug)]
struct Closing {
    lap: Current,
    counted: bool,
    frames: u32,
}

/// Découpe le flux d'images en tours et suit le stint en cours.
#[derive(Debug)]
pub struct Recorder {
    target: u32,
    /// Tours de chauffe après une sortie des stands, celui-ci compris.
    warm_up: u32,
    /// Tours bouclés depuis la dernière sortie des stands, si on l'a vue.
    since_pit: Option<u32>,
    state: StintState,
    laps: Vec<LapView>,
    current: Option<Current>,
    closing: Option<Closing>,
    completed: u32,
    last_current_ms: i32,
    last_emitted_ms: i32,
    fuel_start: Option<f32>,
    /// Meilleur tour du stint : (position, temps), positions croissantes.
    reference: Vec<(f32, f32)>,
    reference_ms: i32,
    delta_ms: Option<i32>,
}

impl Default for Recorder {
    fn default() -> Self {
        Recorder::new(DEFAULT_TARGET_LAPS, DEFAULT_WARM_UP)
    }
}

impl Recorder {
    pub fn new(target: u32, warm_up: u32) -> Self {
        Recorder {
            target: target.max(1),
            warm_up,
            since_pit: None,
            state: StintState::Running,
            laps: Vec::new(),
            current: None,
            closing: None,
            completed: 0,
            last_current_ms: 0,
            last_emitted_ms: 0,
            fuel_start: None,
            reference: Vec::new(),
            reference_ms: 0,
            delta_ms: None,
        }
    }

    pub fn state(&self) -> StintState {
        self.state
    }

    pub fn pause(&mut self) {
        if self.state == StintState::Running {
            self.state = StintState::Paused;
            self.drop_current();
        }
    }

    pub fn resume(&mut self) {
        if self.state == StintState::Paused {
            self.state = StintState::Running;
        }
    }

    pub fn finish(&mut self) {
        self.state = StintState::Done;
        self.drop_current();
    }

    /// Abandonne le tour en cours, par exemple quand le jeu disparaît.
    pub fn drop_current(&mut self) {
        self.current = None;
        self.closing = None;
        self.delta_ms = None;
    }

    /// Avale une image et rend le tour qui vient de se terminer, s'il y en a un.
    pub fn feed(&mut self, f: &Frame) -> Option<Lap> {
        if self.state != StintState::Running || f.status != GameStatus::Live {
            return None;
        }
        if self.fuel_start.is_none() {
            self.fuel_start = Some(f.fuel);
        }

        let Some(current) = self.current.as_mut() else {
            self.restart(f);
            return None;
        };

        if f.completed_laps < self.completed {
            // Séance relancée : ce qui était en cours ne vaut plus rien.
            self.closing = None;
            self.restart(f);
            return None;
        }

        let counted = f.completed_laps > self.completed;
        let clock_reset = f.current_ms < self.last_current_ms - 1_000;
        self.completed = f.completed_laps;
        self.last_current_ms = f.current_ms;

        if clock_reset || (counted && self.closing.is_none()) {
            let lap = std::mem::replace(current, Current::start(f));
            // Deux remises à zéro d'affilée : la première n'était pas un tour.
            self.closing = Some(Closing {
                lap,
                counted,
                frames: 0,
            });
            if !clock_reset {
                // Compteur en avance sur le chrono : le nouveau tour ne
                // commence vraiment qu'à la remise à zéro.
                self.current = None;
            }
        } else if let (true, Some(c)) = (counted, self.closing.as_mut()) {
            c.counted = true;
        }

        if let Some(current) = self.current.as_mut() {
            current.push(f);
        }
        self.delta_ms = self.delta(f);
        self.try_close(f)
    }

    fn restart(&mut self, f: &Frame) {
        // Compteur en avance sur le chrono : on attend la remise à zéro.
        if self.closing.is_some() && f.current_ms > LAP_START_MS {
            return;
        }
        self.completed = f.completed_laps;
        self.last_current_ms = f.current_ms;
        if self.closing.is_none() {
            self.last_emitted_ms = f.last_ms;
        }
        let mut current = Current::start(f);
        current.push(f);
        self.current = Some(current);
        self.delta_ms = None;
    }

    fn try_close(&mut self, f: &Frame) -> Option<Lap> {
        let closing = self.closing.as_mut()?;
        closing.frames += 1;
        let expired = closing.frames >= CLOSING_FRAMES;
        if !closing.counted {
            if expired {
                self.closing = None;
            }
            return None;
        }
        let seen = closing.lap.max_ms;
        let time = if (f.last_ms - seen).abs() <= TIME_TOLERANCE_MS {
            f.last_ms
        } else if !expired {
            return None;
        } else if f.last_ms > 0 && f.last_ms != self.last_emitted_ms {
            f.last_ms
        } else {
            seen
        };
        let closing = self.closing.take()?;
        self.last_emitted_ms = time;
        Some(self.complete(closing.lap, time, f.kind))
    }

    fn complete(&mut self, current: Current, time_ms: i32, kind: SessionKind) -> Lap {
        let mut lap = current.finish(self.laps.len() as u32 + 1, time_ms);
        self.since_pit = match lap.status {
            LapStatus::OutLap => Some(1),
            LapStatus::InLap | LapStatus::Partial => None,
            _ => self.since_pit.map(|n| n + 1),
        };
        // En course, tous les tours comptent.
        let warming = self.since_pit.is_some_and(|n| n <= self.warm_up);
        if lap.status == LapStatus::Valid && warming && kind != SessionKind::Race {
            lap.status = LapStatus::WarmUp;
        }
        self.laps.push(LapView {
            number: lap.number,
            time_ms,
            sectors: lap.sectors.clone(),
            status: lap.status,
        });
        self.sort_out_slow_laps();
        lap.status = self.laps[lap.number as usize - 1].status;

        if lap.status == LapStatus::Valid
            && (self.reference.is_empty() || time_ms < self.reference_ms)
        {
            self.reference = monotonic(&lap.samples);
            self.reference_ms = time_ms;
        }
        if self.valid() >= self.target {
            self.finish();
        }
        lap
    }

    fn sort_out_slow_laps(&mut self) {
        let clean = |l: &LapView| matches!(l.status, LapStatus::Valid | LapStatus::Slow);
        let Some(best) = self
            .laps
            .iter()
            .filter(|l| clean(l))
            .map(|l| l.time_ms)
            .min()
        else {
            return;
        };
        for lap in self.laps.iter_mut().filter(|l| clean(l)) {
            lap.status = if f64::from(lap.time_ms) > f64::from(best) * SLOW_LAP_FACTOR {
                LapStatus::Slow
            } else {
                LapStatus::Valid
            };
        }
    }

    pub fn valid(&self) -> u32 {
        self.laps
            .iter()
            .filter(|l| l.status == LapStatus::Valid)
            .count() as u32
    }

    fn delta(&self, f: &Frame) -> Option<i32> {
        let r = &self.reference;
        let i = r.partition_point(|(p, _)| *p <= f.pos);
        if i == 0 || i >= r.len() {
            return None;
        }
        let ((p0, t0), (p1, t1)) = (r[i - 1], r[i]);
        let t = t0 + (t1 - t0) * (f.pos - p0) / (p1 - p0);
        Some((f.current_ms as f32 - t).round() as i32)
    }

    /// Statuts à jour de tous les tours : un nouveau meilleur temps peut en
    /// écarter d'anciens.
    pub fn statuses(&self) -> impl Iterator<Item = (u32, LapStatus)> + '_ {
        self.laps.iter().map(|l| (l.number, l.status))
    }

    /// Les tours bouclés, avec leur statut du moment.
    pub fn laps(&self) -> &[LapView] {
        &self.laps
    }

    /// Temps des secteurs déjà bouclés dans le tour en cours.
    pub fn sectors(&self) -> &[i32] {
        self.current.as_ref().map_or(&[], |c| &c.sectors)
    }

    /// Écart au meilleur tour au même endroit du circuit.
    pub fn delta_ms(&self) -> Option<i32> {
        self.delta_ms
    }

    pub fn view(&self) -> StintView {
        let valid = || {
            self.laps
                .iter()
                .filter(|l| l.status == LapStatus::Valid)
                .map(|l| l.time_ms)
        };
        let best = valid().min();
        StintView {
            state: self.state,
            target: self.target,
            warm_up: self.warm_up,
            valid: self.valid(),
            laps: self.laps.clone(),
            best_ms: best,
            spread_ms: match (best, valid().max()) {
                (Some(a), Some(b)) if self.valid() > 1 => Some(b - a),
                _ => None,
            },
            fuel_start: self.fuel_start,
            current_lap: self.laps.len() as u32 + 1,
            sectors: self
                .current
                .as_ref()
                .map(|c| c.sectors.clone())
                .unwrap_or_default(),
            delta_ms: self.delta_ms,
        }
    }
}

fn monotonic(samples: &[Sample]) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(samples.len());
    for s in samples {
        // Autour de la ligne, la position peut encore valoir 0,99 au début du tour.
        if out.is_empty() && s.pos > 0.5 {
            continue;
        }
        if out.last().is_none_or(|(p, _)| s.pos > *p) {
            out.push((s.pos, s.time_ms));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Simule le jeu : une image toutes les 20 ms.
    struct Game {
        f: Frame,
    }

    impl Game {
        fn new() -> Self {
            Game {
                f: Frame {
                    status: GameStatus::Live,
                    speed: 150.0,
                    fuel: 40.0,
                    ..Default::default()
                },
            }
        }

        fn lap(&mut self, r: &mut Recorder, ms: i32, tweak: impl Fn(&mut Frame)) -> Vec<Lap> {
            let mut out = Vec::new();
            for t in (0..ms).step_by(20) {
                self.f.current_ms = t;
                self.f.pos = t as f32 / ms as f32;
                let sector = (self.f.pos * 3.0) as u32;
                if sector > self.f.sector {
                    self.f.last_sector_ms = ms / 3;
                }
                self.f.sector = sector;
                let mut f = self.f;
                tweak(&mut f);
                out.extend(r.feed(&f));
            }
            self.f.completed_laps += 1;
            self.f.last_ms = ms;
            out
        }
    }

    fn clean(_: &mut Frame) {}

    #[test]
    fn decoupe_les_tours_et_les_secteurs() {
        let (mut g, mut r) = (Game::new(), Recorder::new(5, 0));
        assert!(g.lap(&mut r, 90_000, clean).is_empty());
        let laps = g.lap(&mut r, 90_300, clean);
        assert_eq!(laps.len(), 1);
        assert_eq!(laps[0].time_ms, 90_000);
        assert_eq!(laps[0].sectors, vec![30_000, 30_000, 30_000]);
        assert_eq!(laps[0].status, LapStatus::Valid);
        assert_eq!(laps[0].samples.len(), 4_500);
    }

    #[test]
    fn accepte_un_chrono_mis_a_jour_en_retard() {
        for lead in [true, false] {
            let (mut g, mut r) = (Game::new(), Recorder::new(5, 0));
            g.lap(&mut r, 90_000, clean);
            let mut laps = Vec::new();
            if lead {
                // Compteur de tours en avance sur la remise à zéro du chrono.
                let f = Frame {
                    current_ms: 90_010,
                    last_ms: 0,
                    pos: 0.0,
                    ..g.f
                };
                laps.extend(r.feed(&f));
            } else {
                // Chrono remis à zéro avant le compteur de tours.
                let f = Frame {
                    completed_laps: 0,
                    current_ms: 0,
                    last_ms: 0,
                    pos: 0.0,
                    sector: 0,
                    ..g.f
                };
                laps.extend(r.feed(&f));
            }
            laps.extend(g.lap(&mut r, 91_000, clean));
            assert_eq!(laps.len(), 1, "lead={lead}");
            assert_eq!(laps[0].time_ms, 90_000);
            let next = g.lap(&mut r, 90_000, clean);
            assert_eq!(next[0].time_ms, 91_000);
            assert_eq!(next[0].status, LapStatus::Valid);
        }
    }

    #[test]
    fn ecarte_les_tours_rates() {
        let (mut g, mut r) = (Game::new(), Recorder::new(9, 0));
        g.lap(&mut r, 100_000, |f| f.in_pit = f.pos < 0.05);
        g.lap(&mut r, 90_000, |f| {
            f.tyres_out = if f.pos > 0.4 && f.pos < 0.45 { 3 } else { 0 }
        });
        g.lap(&mut r, 90_000, clean);
        g.lap(&mut r, 95_000, clean);
        g.lap(&mut r, 90_400, |f| f.tyres_out = 2);
        g.lap(&mut r, 90_000, clean);
        let v = r.view();
        let got: Vec<_> = v.laps.iter().map(|l| l.status).collect();
        use LapStatus::*;
        assert_eq!(got, [OutLap, OffTrack, Valid, Slow, Valid]);
        assert_eq!(
            (v.valid, v.best_ms, v.spread_ms),
            (2, Some(90_000), Some(400))
        );
    }

    #[test]
    fn les_tours_de_chauffe_ne_comptent_pas() {
        let run = |kind| {
            let (mut g, mut r) = (Game::new(), Recorder::new(9, 2));
            g.f.kind = kind;
            g.lap(&mut r, 100_000, |f| f.in_pit = f.pos < 0.05);
            for _ in 0..3 {
                g.lap(&mut r, 90_000, clean);
            }
            r.statuses().map(|s| s.1).collect::<Vec<_>>()
        };
        use LapStatus::*;
        assert_eq!(run(SessionKind::Practice), [OutLap, WarmUp, Valid]);
        assert_eq!(run(SessionKind::Race), [OutLap, Valid, Valid]);
        // Sans sortie des stands vue, les pneus sont déjà chauds.
        let (mut g, mut r) = (Game::new(), Recorder::new(9, 2));
        g.lap(&mut r, 90_000, clean);
        g.lap(&mut r, 90_000, clean);
        assert_eq!(r.view().valid, 1);
    }

    #[test]
    fn un_nouveau_meilleur_temps_ecarte_les_anciens_tours() {
        let (mut g, mut r) = (Game::new(), Recorder::new(9, 0));
        g.lap(&mut r, 95_000, clean);
        g.lap(&mut r, 90_000, clean);
        g.lap(&mut r, 90_000, clean);
        assert_eq!(r.statuses().next(), Some((1, LapStatus::Slow)));
    }

    #[test]
    fn un_retour_aux_stands_ne_compte_pas_comme_un_tour() {
        let (mut g, mut r) = (Game::new(), Recorder::new(5, 0));
        g.lap(&mut r, 90_000, clean);
        // Chrono remis à zéro sans que le compteur bouge.
        g.f.completed_laps -= 1;
        g.f.last_ms = 0;
        assert!(g.lap(&mut r, 90_000, clean).is_empty());
        assert_eq!(g.lap(&mut r, 90_000, clean).len(), 1);
    }

    #[test]
    fn un_tour_pris_en_route_est_partiel() {
        let (mut g, mut r) = (Game::new(), Recorder::new(5, 0));
        r.pause();
        g.lap(&mut r, 90_000, clean);
        r.resume();
        let f = Frame {
            current_ms: 40_000,
            pos: 0.44,
            sector: 1,
            ..g.f
        };
        r.feed(&f);
        g.f.completed_laps += 1;
        let laps = g.lap(&mut r, 90_000, clean);
        assert_eq!(laps[0].status, LapStatus::Partial);
        assert!(laps[0].sectors.is_empty());
    }

    #[test]
    fn le_stint_se_termine_a_l_objectif() {
        let (mut g, mut r) = (Game::new(), Recorder::new(2, 0));
        for _ in 0..4 {
            g.lap(&mut r, 90_000, clean);
        }
        assert_eq!(r.state(), StintState::Done);
        assert_eq!(r.view().laps.len(), 2);
    }

    #[test]
    fn calcule_l_ecart_au_meilleur() {
        let (mut g, mut r) = (Game::new(), Recorder::new(5, 0));
        g.lap(&mut r, 90_000, clean);
        g.lap(&mut r, 91_000, |f| {
            if f.pos > 0.5 {
                f.status = GameStatus::Pause
            }
        });
        // À mi-tour, on a perdu la moitié d'une seconde.
        let d = r.view().delta_ms.unwrap();
        assert!((d - 500).abs() < 30, "{d}");
    }
}
