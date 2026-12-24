use crate::Frame;
use serde::{Deserialize, Serialize};

pub type Channel = &'static str;

macro_rules! sample {
    ($($name:ident = $from:expr;)*) => {
        /// Un point enregistré pendant un tour.
        #[derive(Debug, Clone, Copy, PartialEq, Default)]
        pub struct Sample { $(pub $name: f32,)* }

        /// Noms des voies, dans l'ordre d'écriture.
        pub const CHANNELS: &[Channel] = &[$(stringify!($name),)*];

        impl Sample {
            pub fn values(&self) -> [f32; CHANNELS.len()] { [$(self.$name,)*] }

            pub fn set(&mut self, channel: &str, value: f32) {
                match channel { $(stringify!($name) => self.$name = value,)* _ => {} }
            }
        }

        impl From<&Frame> for Sample {
            fn from(f: &Frame) -> Self { Sample { $($name: ($from)(f),)* } }
        }
    };
}

sample! {
    time_ms = |f: &Frame| f.current_ms as f32;
    pos = |f: &Frame| f.pos;
    x = |f: &Frame| f.world[0];
    y = |f: &Frame| f.world[1];
    z = |f: &Frame| f.world[2];
    speed = |f: &Frame| f.speed;
    gas = |f: &Frame| f.gas;
    brake = |f: &Frame| f.brake;
    clutch = |f: &Frame| f.clutch;
    steer = |f: &Frame| f.steer;
    gear = |f: &Frame| f.gear as f32;
    rpm = |f: &Frame| f.rpm as f32;
    fuel = |f: &Frame| f.fuel;
    g_lat = |f: &Frame| f.acc_g[0];
    g_vert = |f: &Frame| f.acc_g[1];
    g_long = |f: &Frame| f.acc_g[2];
    yaw_rate = |f: &Frame| f.yaw_rate;
    ride_front = |f: &Frame| f.ride_height[0];
    ride_rear = |f: &Frame| f.ride_height[1];
    tyres_out = |f: &Frame| f.tyres_out as f32;
    pressure_fl = |f: &Frame| f.tyres[0].pressure;
    pressure_fr = |f: &Frame| f.tyres[1].pressure;
    pressure_rl = |f: &Frame| f.tyres[2].pressure;
    pressure_rr = |f: &Frame| f.tyres[3].pressure;
    core_fl = |f: &Frame| f.tyres[0].core;
    core_fr = |f: &Frame| f.tyres[1].core;
    core_rl = |f: &Frame| f.tyres[2].core;
    core_rr = |f: &Frame| f.tyres[3].core;
    inner_fl = |f: &Frame| f.tyres[0].inner;
    inner_fr = |f: &Frame| f.tyres[1].inner;
    inner_rl = |f: &Frame| f.tyres[2].inner;
    inner_rr = |f: &Frame| f.tyres[3].inner;
    middle_fl = |f: &Frame| f.tyres[0].middle;
    middle_fr = |f: &Frame| f.tyres[1].middle;
    middle_rl = |f: &Frame| f.tyres[2].middle;
    middle_rr = |f: &Frame| f.tyres[3].middle;
    outer_fl = |f: &Frame| f.tyres[0].outer;
    outer_fr = |f: &Frame| f.tyres[1].outer;
    outer_rl = |f: &Frame| f.tyres[2].outer;
    outer_rr = |f: &Frame| f.tyres[3].outer;
    load_fl = |f: &Frame| f.tyres[0].load;
    load_fr = |f: &Frame| f.tyres[1].load;
    load_rl = |f: &Frame| f.tyres[2].load;
    load_rr = |f: &Frame| f.tyres[3].load;
    slip_fl = |f: &Frame| f.tyres[0].slip;
    slip_fr = |f: &Frame| f.tyres[1].slip;
    slip_rl = |f: &Frame| f.tyres[2].slip;
    slip_rr = |f: &Frame| f.tyres[3].slip;
    travel_fl = |f: &Frame| f.tyres[0].travel;
    travel_fr = |f: &Frame| f.tyres[1].travel;
    travel_rl = |f: &Frame| f.tyres[2].travel;
    travel_rr = |f: &Frame| f.tyres[3].travel;
    stop_fl = |f: &Frame| f.tyres[0].travel_max;
    stop_fr = |f: &Frame| f.tyres[1].travel_max;
    stop_rl = |f: &Frame| f.tyres[2].travel_max;
    stop_rr = |f: &Frame| f.tyres[3].travel_max;
    brake_fl = |f: &Frame| f.tyres[0].brake_temp;
    brake_fr = |f: &Frame| f.tyres[1].brake_temp;
    brake_rl = |f: &Frame| f.tyres[2].brake_temp;
    brake_rr = |f: &Frame| f.tyres[3].brake_temp;
    spin_fl = |f: &Frame| f.tyres[0].spin;
    spin_fr = |f: &Frame| f.tyres[1].spin;
    spin_rl = |f: &Frame| f.tyres[2].spin;
    spin_rr = |f: &Frame| f.tyres[3].spin;
    life_fl = |f: &Frame| f.tyres[0].life;
    life_fr = |f: &Frame| f.tyres[1].life;
    life_rl = |f: &Frame| f.tyres[2].life;
    life_rr = |f: &Frame| f.tyres[3].life;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LapStatus {
    Valid,
    /// Départ depuis les stands.
    OutLap,
    /// Pneus encore froids après la sortie des stands.
    WarmUp,
    /// Passage par les stands pendant le tour.
    InLap,
    /// Départ arrêté (course).
    StandingStart,
    /// Trop de roues hors piste.
    OffTrack,
    /// Tour pris en cours de route.
    Partial,
    /// Tour propre mais bien plus lent que le meilleur du stint.
    Slow,
}

/// Conditions de piste d'un tour.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Weather {
    /// Températures en °C.
    pub air_temp: f32,
    pub road_temp: f32,
    /// Adhérence de la piste, de 0 à 1. 0 si inconnue.
    pub grip: f32,
    /// Vent en km/h.
    pub wind: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lap {
    /// Numéro dans le stint, à partir de 1.
    pub number: u32,
    pub time_ms: i32,
    /// Temps de chaque secteur. Vide si un secteur a été manqué.
    pub sectors: Vec<i32>,
    pub status: LapStatus,
    pub weather: Weather,
    pub samples: Vec<Sample>,
}
