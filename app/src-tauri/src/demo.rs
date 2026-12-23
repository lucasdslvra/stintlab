//! Démonstration : un circuit et une voiture inventés, pour découvrir l'app
//! sans lancer le jeu. Rien de ce qu'elle produit n'est enregistré.

use std::f32::consts::TAU;
use std::sync::LazyLock;
use std::time::Instant;
use stintlab_core::{
    Frame, GameStatus, Point, Section, SessionInfo, SessionKind, Source, TrackMap, Tyre,
};

/// Le temps passe plus vite que dans la réalité, pour voir un stint entier.
const SPEED_UP: f32 = 3.0;
const POINTS: usize = 600;
const G: f32 = 9.81;
const MAX_RPM: f32 = 8_800.0;
/// Rythme de chaque tour ; le premier sort des stands, le quatrième déborde.
const PACE: [f32; 7] = [1.12, 1.006, 1.002, 1.018, 1.0, 1.0035, 1.0015];
const WIDE_LAP: usize = 3;

struct Track {
    points: Vec<Point>,
    /// Vitesse en m/s, temps de passage en s, courbure signée en 1/m.
    speed: Vec<f32>,
    time: Vec<f32>,
    curve: Vec<f32>,
    lap: f32,
}

static TRACK: LazyLock<Track> = LazyLock::new(|| {
    let at = |i: usize| {
        let a = TAU * i as f32 / POINTS as f32;
        let r = 300.0
            * (1.0
                + 0.24 * (2.0 * a + 0.4).cos()
                + 0.17 * (3.0 * a + 1.3).sin()
                + 0.07 * (5.0 * a).cos());
        Point {
            x: 1.45 * r * a.cos(),
            z: 0.8 * r * a.sin(),
        }
    };
    let points: Vec<Point> = (0..POINTS).map(at).collect();
    let next = |i: usize| (i + 1) % POINTS;
    let prev = |i: usize| (i + POINTS - 1) % POINTS;
    let dist = |i: usize| {
        let (a, b) = (points[i], points[next(i)]);
        (b.x - a.x).hypot(b.z - a.z)
    };
    let curve: Vec<f32> = (0..POINTS)
        .map(|i| {
            let (a, b, c) = (points[prev(i)], points[i], points[next(i)]);
            let turn = ((b.x - a.x) * (c.z - b.z) - (b.z - a.z) * (c.x - b.x))
                .atan2((b.x - a.x) * (c.x - b.x) + (b.z - a.z) * (c.z - b.z));
            turn / dist(i)
        })
        .collect();
    // Vitesse limite en virage, puis ce que permettent moteur et freins.
    let mut speed: Vec<f32> = curve
        .iter()
        .map(|c| (1.5 * G / c.abs().max(1e-4)).sqrt().min(72.0))
        .collect();
    for _ in 0..2 {
        for i in 0..POINTS {
            let push = 2.0 * dist(i) * (6.5 - speed[i] * 0.07);
            speed[next(i)] = speed[next(i)].min((speed[i].powi(2) + push).sqrt());
        }
        for i in (0..POINTS).rev() {
            let brake = 2.0 * dist(i) * 12.0;
            speed[i] = speed[i].min((speed[next(i)].powi(2) + brake).sqrt());
        }
    }
    let mut time = Vec::with_capacity(POINTS);
    let mut lap = 0.0;
    for i in 0..POINTS {
        time.push(lap);
        lap += dist(i) / ((speed[i] + speed[next(i)]) / 2.0);
    }
    Track {
        points,
        speed,
        time,
        curve,
        lap,
    }
});

enum Clock {
    Real(Instant),
    /// Avance d'un pas fixe à chaque lecture, pour les tests.
    #[cfg_attr(not(test), allow(dead_code))]
    Step(u32),
}

pub struct DemoSource {
    clock: Clock,
    last: f32,
    lap: usize,
    lap_time: f32,
    total: f32,
    last_ms: i32,
    last_sector_ms: i32,
    sector: u32,
    sector_start: f32,
}

impl Default for DemoSource {
    fn default() -> Self {
        DemoSource::with(Clock::Real(Instant::now()))
    }
}

impl DemoSource {
    fn with(clock: Clock) -> Self {
        DemoSource {
            clock,
            last: 0.0,
            lap: 0,
            lap_time: 0.0,
            total: 0.0,
            last_ms: 0,
            last_sector_ms: 0,
            sector: 0,
            sector_start: 0.0,
        }
    }

    #[cfg(test)]
    pub fn stepped(ms: u32) -> Self {
        DemoSource::with(Clock::Step(ms))
    }

    pub fn track_map() -> TrackMap {
        let corner = |name: &str, start, end| Section {
            name: name.into(),
            start,
            end,
        };
        TrackMap {
            outline: TRACK.points.clone(),
            sections: vec![
                corner("Virage 1", 0.09, 0.17),
                corner("Virage 2", 0.29, 0.41),
                corner("Virage 3", 0.50, 0.58),
                corner("Virage 4", 0.65, 0.75),
                corner("Virage 5", 0.86, 0.94),
            ],
        }
    }

    fn pace(&self) -> f32 {
        // Le tour de sortie des stands ne se présente qu'une fois.
        PACE.get(self.lap)
            .copied()
            .unwrap_or_else(|| PACE[1 + self.lap % (PACE.len() - 1)])
    }
}

impl Source for DemoSource {
    fn poll(&mut self) -> Option<Frame> {
        let step = match &self.clock {
            Clock::Real(start) => {
                let now = start.elapsed().as_secs_f32() * SPEED_UP;
                let step = now - self.last;
                self.last = now;
                step
            }
            Clock::Step(ms) => *ms as f32 / 1_000.0,
        };
        let t = &*TRACK;
        self.total += step;
        self.lap_time += step;
        let length = t.lap * self.pace();
        if self.lap_time >= length {
            self.last_ms = (length * 1_000.0) as i32;
            self.last_sector_ms = ((length - self.sector_start) * 1_000.0) as i32;
            self.lap_time -= length;
            self.lap += 1;
            self.sector = 0;
            self.sector_start = 0.0;
        }

        // Position sur le tour, interpolée entre deux points.
        let pace = self.pace();
        let ideal = (self.lap_time / pace).min(t.lap);
        let i = t.time.partition_point(|v| *v <= ideal).saturating_sub(1);
        let j = (i + 1) % POINTS;
        let end = t.time.get(i + 1).copied().unwrap_or(t.lap);
        let k = ((ideal - t.time[i]) / (end - t.time[i])).clamp(0.0, 1.0);
        let mix = |a: f32, b: f32| a + (b - a) * k;
        let pos = (i as f32 + k) / POINTS as f32;
        let speed = mix(t.speed[i], t.speed[j]) / pace;
        let long = (t.speed[j].powi(2) - t.speed[i].powi(2))
            / (2.0 * (t.points[j].x - t.points[i].x).hypot(t.points[j].z - t.points[i].z));
        let curve = mix(t.curve[i], t.curve[j]);

        let sector = ((pos * 3.0) as u32).min(2);
        if sector > self.sector {
            self.last_sector_ms = ((self.lap_time - self.sector_start) * 1_000.0) as i32;
            self.sector_start = self.lap_time;
            self.sector = sector;
        }

        let tops = [22.0, 31.0, 41.0, 52.0, 63.0, 76.0];
        let gear = tops.iter().position(|v| speed < *v).unwrap_or(5);
        let warm = 1.0 - (-self.total / 90.0).exp();
        let load = curve.abs().min(0.03) * 300.0;
        let tyre = |n: usize| {
            let front = n < 2;
            // Le circuit tourne toujours plus du même côté.
            let outside = [1.0, 0.0, 1.0, 0.0][n];
            let core = 62.0 + warm * (22.0 + 6.0 * outside + if front { 4.0 } else { 0.0 });
            Tyre {
                pressure: 23.5 + warm * (3.4 + outside * 0.7 + if front { 0.4 } else { 0.0 }),
                core,
                inner: core + 5.0 + load * 0.4,
                middle: core + 1.0,
                outer: core - 6.0 + load * 0.2,
                life: 100.0 - self.total * (0.002 + 0.001 * outside),
                load: 3_200.0 + load * 100.0 * (outside - 0.5),
                slip: load * 0.1,
                travel: 0.05,
                brake_temp: 350.0 + if long < -1.0 { 120.0 } else { 0.0 },
            }
        };
        Some(Frame {
            status: GameStatus::Live,
            kind: SessionKind::Practice,
            completed_laps: self.lap as u32,
            current_ms: (self.lap_time * 1_000.0) as i32,
            last_ms: self.last_ms,
            sector: self.sector,
            last_sector_ms: self.last_sector_ms,
            pos,
            world: [
                mix(t.points[i].x, t.points[j].x),
                0.0,
                mix(t.points[i].z, t.points[j].z),
            ],
            in_pit: self.lap == 0 && pos < 0.04,
            tyres_out: if self.lap == WIDE_LAP && (0.68..0.70).contains(&pos) {
                3
            } else {
                0
            },
            gas: if long < -0.5 {
                0.0
            } else {
                (0.25 + long / 5.0).clamp(0.2, 1.0)
            },
            brake: (-(long + 0.5) / 11.0).clamp(0.0, 1.0),
            clutch: 1.0,
            steer: (curve * 28.0).clamp(-1.0, 1.0),
            gear: gear as i32 + 1,
            rpm: (MAX_RPM * (0.35 + 0.63 * (speed / tops[gear]).min(1.0))) as u32,
            speed: speed * 3.6,
            fuel: 40.0 - self.total * 0.02,
            acc_g: [speed * speed * curve / G, 1.0, long / G],
            yaw_rate: speed * curve,
            ride_height: [0.06, 0.07],
            tyres: [tyre(0), tyre(1), tyre(2), tyre(3)],
            air_temp: 24.0,
            road_temp: 31.0,
            grip: 0.98,
            wind_speed: 6.0,
            wind_direction: 45.0,
        })
    }

    fn session(&mut self) -> Option<SessionInfo> {
        Some(SessionInfo {
            game: "demo".into(),
            car: "Voiture de démonstration".into(),
            track: "Circuit de démonstration".into(),
            layout: String::new(),
            max_rpm: MAX_RPM as u32,
            sector_count: 3,
        })
    }
}
