use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GameStatus {
    #[default]
    Off,
    Replay,
    Live,
    Pause,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionKind {
    #[default]
    Unknown,
    Practice,
    Qualify,
    Race,
    Hotlap,
    TimeAttack,
    Drift,
    Drag,
}

/// Ce qui ne change pas tant qu'on reste dans la même séance.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct SessionInfo {
    /// Identifiant du jeu (« ac »).
    pub game: String,
    /// Dossier de la voiture, par exemple `bmw_m3_gt2`.
    pub car: String,
    /// Dossier du circuit, par exemple `ks_red_bull_ring`.
    pub track: String,
    /// Tracé du circuit, vide s'il n'y en a qu'un.
    pub layout: String,
    pub max_rpm: u32,
    pub sector_count: u32,
    /// Contenance du réservoir en litres, 0 si le jeu ne la donne pas.
    pub tank: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct Tyre {
    /// Pression en psi.
    pub pressure: f32,
    /// Températures en °C.
    pub core: f32,
    pub inner: f32,
    pub middle: f32,
    pub outer: f32,
    /// État du pneu tel que le jeu le donne : 100 = neuf.
    pub life: f32,
    /// Charge verticale en newtons.
    pub load: f32,
    pub slip: f32,
    /// Débattement de suspension en mètres.
    pub travel: f32,
    /// Débattement maxi annoncé par le jeu, en mètres. 0 si inconnu.
    pub travel_max: f32,
    pub brake_temp: f32,
    /// Vitesse de rotation de la roue, en rad/s.
    pub spin: f32,
}

/// Ce qu'on voit de la voiture : ne change rien aux mesures.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CarLook {
    /// Dossier de la livrée. Vide si le jeu ne la donne pas.
    pub skin: String,
    /// Nom de la gomme montée, choisi librement par l'auteur de la voiture.
    pub compound: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Flag {
    #[default]
    None,
    Blue,
    Yellow,
    Black,
    White,
    Chequered,
    Penalty,
}

/// Une image de télémétrie. Les roues sont dans l'ordre AVG, AVD, ARG, ARD.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Frame {
    pub status: GameStatus,
    pub kind: SessionKind,
    pub completed_laps: u32,
    pub current_ms: i32,
    pub last_ms: i32,
    pub sector: u32,
    pub last_sector_ms: i32,
    /// Position sur le tour, de 0 à 1.
    pub pos: f32,
    /// Position dans le monde, en mètres (x, y, z).
    pub world: [f32; 3],
    pub in_pit: bool,
    pub tyres_out: u32,

    pub gas: f32,
    pub brake: f32,
    pub clutch: f32,
    /// Valeur brute du jeu, son unité reste à confirmer en piste.
    pub steer: f32,
    /// -1 = marche arrière, 0 = point mort, 1 = première.
    pub gear: i32,
    pub rpm: u32,
    pub speed: f32,
    pub fuel: f32,
    /// Accélérations en G : latérale, verticale, longitudinale.
    pub acc_g: [f32; 3],
    pub yaw_rate: f32,
    /// Hauteur de caisse avant et arrière, en mètres.
    pub ride_height: [f32; 2],
    pub tyres: [Tyre; 4],

    pub air_temp: f32,
    pub road_temp: f32,
    /// Adhérence de la piste, de 0 à 1.
    pub grip: f32,
    pub wind_speed: f32,
    pub wind_direction: f32,

    /// Longueur de la course en tours, 0 si elle n'est pas en tours.
    pub race_laps: u32,
    /// Temps restant dans la séance, brut : l'unité du jeu reste à confirmer.
    pub time_left: f32,
    /// Course à la durée, et tour de plus une fois le temps écoulé.
    pub timed_race: bool,
    pub extra_lap: bool,
    /// Tours entre lesquels l'arrêt obligatoire doit se faire, et s'il est fait.
    /// À confirmer en piste.
    pub pit_window: (u32, u32),
    pub pit_done: bool,

    /// Place dans la séance, 1 étant la première. 0 si inconnue.
    pub position: u32,
    pub cars: u32,
    pub flag: Flag,
    /// Temps de pénalité donné par le jeu, en secondes.
    pub penalty_s: f32,
    /// Dégâts à l'avant, à l'arrière, à gauche, à droite, puis au centre. Leur
    /// échelle reste à confirmer en piste.
    pub damage: [f32; 5],
}
