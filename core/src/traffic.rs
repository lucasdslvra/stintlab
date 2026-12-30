/// Une voiture en piste, vue de l'extérieur.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rival {
    /// Son numéro dans la séance.
    pub id: u32,
    /// Position dans le monde, en mètres (x, y, z).
    pub world: [f32; 3],
    /// En km/h.
    pub speed: f32,
    /// Position sur le tour, de 0 à 1.
    pub pos: f32,
    pub laps: u32,
    /// 0 si elle n'a pas encore bouclé de tour.
    pub last_ms: i32,
    pub in_pit: bool,
}

/// Toutes les voitures présentes au même instant.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Traffic {
    pub me: Rival,
    pub others: Vec<Rival>,
    /// Longueur du circuit en mètres, 0 si elle est inconnue.
    pub length: f32,
}
