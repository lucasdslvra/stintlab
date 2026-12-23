//! Disposition de la mémoire partagée d'Assetto Corsa (1.14.3 et suivantes).
//!
//! Le jeu publie trois pages, alignées sur 4 octets : `acpmf_physics`,
//! `acpmf_graphics` et `acpmf_static`. Tous les champs acceptent n'importe
//! quelle suite de bits, on peut donc les copier tels quels.

type F4 = [f32; 4];

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Physics {
    pub packet_id: i32,
    pub gas: f32,
    pub brake: f32,
    pub fuel: f32,
    pub gear: i32,
    pub rpms: i32,
    pub steer_angle: f32,
    pub speed_kmh: f32,
    pub velocity: [f32; 3],
    pub acc_g: [f32; 3],
    pub wheel_slip: F4,
    pub wheel_load: F4,
    pub wheels_pressure: F4,
    pub wheel_angular_speed: F4,
    pub tyre_wear: F4,
    pub tyre_dirty_level: F4,
    pub tyre_core_temperature: F4,
    pub camber_rad: F4,
    pub suspension_travel: F4,
    pub drs: f32,
    pub tc: f32,
    pub heading: f32,
    pub pitch: f32,
    pub roll: f32,
    pub cg_height: f32,
    pub car_damage: [f32; 5],
    pub number_of_tyres_out: i32,
    pub pit_limiter_on: i32,
    pub abs: f32,
    pub kers_charge: f32,
    pub kers_input: f32,
    pub auto_shifter_on: i32,
    pub ride_height: [f32; 2],
    pub turbo_boost: f32,
    pub ballast: f32,
    pub air_density: f32,
    pub air_temp: f32,
    pub road_temp: f32,
    pub local_angular_vel: [f32; 3],
    pub final_ff: f32,
    pub performance_meter: f32,
    pub engine_brake: i32,
    pub ers_recovery_level: i32,
    pub ers_power_level: i32,
    pub ers_heat_charging: i32,
    pub ers_is_charging: i32,
    pub kers_current_kj: f32,
    pub drs_available: i32,
    pub drs_enabled: i32,
    pub brake_temp: F4,
    pub clutch: f32,
    pub tyre_temp_i: F4,
    pub tyre_temp_m: F4,
    pub tyre_temp_o: F4,
    pub is_ai_controlled: i32,
    pub tyre_contact_point: [[f32; 3]; 4],
    pub tyre_contact_normal: [[f32; 3]; 4],
    pub tyre_contact_heading: [[f32; 3]; 4],
    pub brake_bias: f32,
    pub local_velocity: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Graphics {
    pub packet_id: i32,
    pub status: i32,
    pub session: i32,
    pub current_time: [u16; 15],
    pub last_time: [u16; 15],
    pub best_time: [u16; 15],
    pub split: [u16; 15],
    pub completed_laps: i32,
    pub position: i32,
    pub i_current_time: i32,
    pub i_last_time: i32,
    pub i_best_time: i32,
    pub session_time_left: f32,
    pub distance_traveled: f32,
    pub is_in_pit: i32,
    pub current_sector_index: i32,
    pub last_sector_time: i32,
    pub number_of_laps: i32,
    pub tyre_compound: [u16; 33],
    pub replay_time_multiplier: f32,
    pub normalized_car_position: f32,
    pub car_coordinates: [f32; 3],
    pub penalty_time: f32,
    pub flag: i32,
    pub ideal_line_on: i32,
    pub is_in_pit_lane: i32,
    pub surface_grip: f32,
    pub mandatory_pit_done: i32,
    pub wind_speed: f32,
    pub wind_direction: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Static {
    pub sm_version: [u16; 15],
    pub ac_version: [u16; 15],
    pub number_of_sessions: i32,
    pub num_cars: i32,
    pub car_model: [u16; 33],
    pub track: [u16; 33],
    pub player_name: [u16; 33],
    pub player_surname: [u16; 33],
    pub player_nick: [u16; 33],
    pub sector_count: i32,
    pub max_torque: f32,
    pub max_power: f32,
    pub max_rpm: i32,
    pub max_fuel: f32,
    pub suspension_max_travel: F4,
    pub tyre_radius: F4,
    pub max_turbo_boost: f32,
    pub air_temp: f32,
    pub road_temp: f32,
    pub penalties_enabled: i32,
    pub aid_fuel_rate: f32,
    pub aid_tire_rate: f32,
    pub aid_mechanical_damage: f32,
    pub aid_allow_tyre_blankets: i32,
    pub aid_stability: f32,
    pub aid_auto_clutch: i32,
    pub aid_auto_blip: i32,
    pub has_drs: i32,
    pub has_ers: i32,
    pub has_kers: i32,
    pub kers_max_j: f32,
    pub engine_brake_settings_count: i32,
    pub ers_power_controller_count: i32,
    pub track_spline_length: f32,
    pub track_configuration: [u16; 33],
    pub ers_max_j: f32,
    pub is_timed_race: i32,
    pub has_extra_lap: i32,
    pub car_skin: [u16; 33],
    pub reversed_grid_positions: i32,
    pub pit_window_start: i32,
    pub pit_window_end: i32,
}

/// Lit une chaîne UTF-16 terminée par un zéro.
pub fn text(raw: &[u16]) -> String {
    let end = raw.iter().position(|c| *c == 0).unwrap_or(raw.len());
    String::from_utf16_lossy(&raw[..end]).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    // Tailles et décalages de référence, calculés à partir de la déclaration
    // `sim_info.py` (AC 1.14.3) qu'utilisent les apps Python du jeu.
    #[test]
    fn la_disposition_est_celle_du_jeu() {
        assert_eq!(size_of::<Physics>(), 580);
        assert_eq!(offset_of!(Physics, air_temp), 288);
        assert_eq!(offset_of!(Physics, brake_temp), 348);
        assert_eq!(offset_of!(Physics, tyre_temp_i), 368);
        assert_eq!(offset_of!(Physics, brake_bias), 564);

        assert_eq!(size_of::<Graphics>(), 296);
        assert_eq!(offset_of!(Graphics, tyre_compound), 176);
        assert_eq!(offset_of!(Graphics, car_coordinates), 252);
        assert_eq!(offset_of!(Graphics, surface_grip), 280);

        assert_eq!(size_of::<Static>(), 684);
        assert_eq!(offset_of!(Static, sector_count), 400);
        assert_eq!(offset_of!(Static, max_rpm), 412);
        assert_eq!(offset_of!(Static, track_spline_length), 520);
        assert_eq!(offset_of!(Static, track_configuration), 524);
        assert_eq!(offset_of!(Static, ers_max_j), 592);
        assert_eq!(offset_of!(Static, pit_window_end), 680);
    }

    #[test]
    fn lit_les_chaines_du_jeu() {
        let raw: Vec<u16> = "mugello\0\0reste".encode_utf16().collect();
        assert_eq!(text(&raw), "mugello");
    }
}
