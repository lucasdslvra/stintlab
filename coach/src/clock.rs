//! Temps restant de la séance. Les sources ne s'accordent pas sur l'unité que
//! donne le jeu, secondes ou millisecondes : on la déduit en le regardant baisser.

const WATCH_MS: u64 = 3_000;
/// Sans image depuis ce temps, le jeu était en pause : on recommence à compter.
const GAP_MS: u64 = 500;

#[derive(Debug, Default)]
pub struct SessionClock {
    start: Option<(u64, f32)>,
    last: u64,
    /// Millisecondes par unité du jeu.
    unit: Option<f32>,
}

impl SessionClock {
    /// Temps restant en ms, `None` tant que l'unité est inconnue ou si la
    /// séance n'a pas de limite de temps.
    pub fn feed(&mut self, now: u64, raw: f32) -> Option<i64> {
        if !raw.is_finite() || raw <= 0.0 {
            self.start = None;
            return None;
        }
        let paused = now.saturating_sub(self.last) > GAP_MS;
        self.last = now;
        match self.start {
            Some((at, value)) if !paused && raw <= value => {
                let elapsed = now - at;
                if elapsed >= WATCH_MS {
                    let per_ms = (value - raw) / elapsed as f32;
                    self.unit = match per_ms {
                        x if (0.0007..0.0013).contains(&x) => Some(1_000.0),
                        x if (0.7..1.3).contains(&x) => Some(1.0),
                        _ => None,
                    };
                    self.start = Some((now, raw));
                }
            }
            _ => self.start = Some((now, raw)),
        }
        self.unit.map(|u| (raw * u) as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(seconds: u64, raw: impl Fn(u64) -> f32) -> Option<i64> {
        let mut clock = SessionClock::default();
        (0..seconds * 100)
            .map(|i| clock.feed(i * 10, raw(i * 10)))
            .last()?
    }

    #[test]
    fn devine_l_unite_du_jeu() {
        let near = |v: Option<i64>| assert!((v.unwrap() - 590_000).abs() < 100, "{v:?}");
        near(after(10, |ms| 600.0 - ms as f32 / 1_000.0));
        near(after(10, |ms| 600_000.0 - ms as f32));
    }

    #[test]
    fn se_tait_sans_limite_de_temps() {
        assert_eq!(after(10, |_| 1_800.0), None);
        assert_eq!(after(10, |ms| -(ms as f32)), None);
    }
}
