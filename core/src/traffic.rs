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

/// Ce qu'une voiture a à bord. Le joueur porte le numéro 0.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Supplies {
    /// Le même numéro que dans [`Rival`].
    pub id: u32,
    /// `None` pour la voiture d'un autre pilote en ligne.
    pub physics: Option<Physics>,
    /// Nom court du type de pneus, vide s'il est inconnu.
    pub tyres: String,
}

/// Ce que seul le PC qui fait rouler la voiture connaît.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Physics {
    /// En litres.
    pub fuel: f32,
    /// Du pneu le plus usé, de 0 neuf à 1 fini.
    pub wear: f32,
    /// Compteur du pneu qui a le plus roulé, remis à zéro avec un pneu neuf.
    pub km: f32,
}
