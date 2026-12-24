use stintlab_core::{Lap, Point, Sample, CHANNELS};

/// Un tour ramené à des points régulièrement espacés sur le circuit, pour
/// pouvoir comparer deux tours au même endroit.
pub struct Grid {
    samples: Vec<Sample>,
    lap_ms: f32,
}

impl Grid {
    pub fn new(lap: &Lap, points: usize) -> Option<Self> {
        let clean = increasing(&lap.samples);
        // Un tour troué fausserait tout : on exige des points d'un bout à l'autre.
        let (first, last) = (clean.first()?, clean.last()?);
        if first.pos > 0.03 || last.pos < 0.97 || clean.len() < 50 {
            return None;
        }
        let mut next = 0;
        let samples = (0..points)
            .map(|i| {
                let pos = i as f32 / points as f32;
                while next < clean.len() && clean[next].pos <= pos {
                    next += 1;
                }
                let mut s = match (next.checked_sub(1).map(|k| clean[k]), clean.get(next)) {
                    (Some(a), Some(b)) => blend(a, b, (pos - a.pos) / (b.pos - a.pos)),
                    (Some(a), None) => *a,
                    (None, b) => b.map(|b| **b).unwrap_or_default(),
                };
                s.pos = pos;
                s
            })
            .collect();
        Some(Grid {
            samples,
            lap_ms: lap.time_ms as f32,
        })
    }

    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }

    pub fn lap_ms(&self) -> f32 {
        self.lap_ms
    }

    pub fn path(&self) -> Vec<Point> {
        self.samples
            .iter()
            .map(|s| Point { x: s.x, z: s.z })
            .collect()
    }

    /// Points entre deux positions. `to` peut dépasser 1, et `from` être
    /// négatif, quand la portion traverse la ligne.
    pub fn range(&self, from: f32, to: f32) -> impl Iterator<Item = &Sample> {
        let n = self.samples.len();
        let index = |p: f32| (p * n as f32).round() as i64;
        (index(from)..index(to)).map(move |i| &self.samples[i.rem_euclid(n as i64) as usize])
    }

    /// Temps passé entre deux positions, en ms.
    pub fn time_between(&self, from: f32, to: f32) -> f32 {
        self.clock(to) - self.clock(from)
    }

    /// Temps depuis le début du tour, en ms.
    pub fn clock(&self, pos: f32) -> f32 {
        let n = self.samples.len();
        let turns = pos.floor();
        let at = (pos - turns) * n as f32;
        let i = (at as usize).min(n - 1);
        let a = self.samples[i].time_ms;
        let b = self.samples.get(i + 1).map_or(self.lap_ms, |s| s.time_ms);
        turns * self.lap_ms + a + (b - a) * (at - i as f32)
    }
}

/// Garde les points qui avancent sur le circuit. Autour de la ligne, la
/// position peut encore valoir 0,99 au tout début du tour.
fn increasing(samples: &[Sample]) -> Vec<&Sample> {
    let mut out: Vec<&Sample> = Vec::with_capacity(samples.len());
    for s in samples {
        match out.last() {
            None if s.pos > 0.5 => {}
            Some(last) if s.pos <= last.pos => {}
            _ => out.push(s),
        }
    }
    out
}

fn blend(a: &Sample, b: &Sample, k: f32) -> Sample {
    let (a, b) = (a.values(), b.values());
    let mut out = Sample::default();
    for (i, name) in CHANNELS.iter().enumerate() {
        out.set(name, a[i] + (b[i] - a[i]) * k);
    }
    out
}
