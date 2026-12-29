//! Quand parler : hors des virages et des freinages, et seulement si la phrase
//! tient avant le prochain.

use stintlab_core::{Frame, Lap};

/// Appui latéral à partir duquel on laisse le pilote tranquille, en G.
const TURNING: f32 = 0.6;
const BRAKING: f32 = 0.05;
/// En dessous, en km/h, la voiture est à l'arrêt ou presque.
const STOPPED: f32 = 15.0;
/// Sans tour de référence, la voiture doit rouler droit depuis ce temps.
const SETTLED_MS: u64 = 700;

fn busy(brake: f32, g_lat: f32) -> bool {
    brake > BRAKING || g_lat.abs() > TURNING
}

/// Les moments chargés du meilleur tour : (position, temps du tour en ms, chargé).
#[derive(Debug, Default)]
pub struct Quiet {
    marks: Vec<(f32, f32, bool)>,
    lap_ms: f32,
    calm_since: Option<u64>,
}

impl Quiet {
    pub fn learn(&mut self, lap: &Lap) {
        self.marks.clear();
        for s in &lap.samples {
            // Autour de la ligne, la position peut encore valoir 0,99.
            let first = self.marks.is_empty() && s.pos > 0.5;
            if !first && self.marks.last().is_none_or(|(p, ..)| s.pos > *p) {
                self.marks.push((s.pos, s.time_ms, busy(s.brake, s.g_lat)));
            }
        }
        self.lap_ms = lap.time_ms as f32;
    }

    /// Temps tranquille devant la voiture, en ms. `None` si elle est occupée.
    pub fn window(&mut self, now: u64, f: &Frame) -> Option<u32> {
        if f.speed < STOPPED || (f.in_pit && f.speed < 90.0) {
            return Some(u32::MAX);
        }
        if busy(f.brake, f.acc_g[0]) || f.tyres_out > 2 {
            self.calm_since = None;
            return None;
        }
        let since = *self.calm_since.get_or_insert(now);
        if self.marks.is_empty() {
            return (now - since >= SETTLED_MS).then_some(u32::MAX);
        }
        let i = self.marks.partition_point(|(p, ..)| *p < f.pos);
        let here = match self.marks.get(i) {
            Some((_, t, _)) => *t,
            None => self.lap_ms,
        };
        let next = |marks: &[(f32, f32, bool)]| marks.iter().find(|m| m.2).map(|m| m.1);
        let ahead = match next(&self.marks[i..]) {
            Some(t) => t - here,
            None => self.lap_ms - here + next(&self.marks).unwrap_or(f32::MAX),
        };
        Some(ahead.max(0.0) as u32)
    }
}
