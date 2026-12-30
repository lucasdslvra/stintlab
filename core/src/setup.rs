use serde::{Deserialize, Serialize};

/// Ce que règle un réglage, quel que soit le jeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Compound,
    Pressure,
    Camber,
    Toe,
    AntiRoll,
    Spring,
    RideHeight,
    Packer,
    BumpStop,
    SlowBump,
    FastBump,
    SlowRebound,
    FastRebound,
    DiffPower,
    DiffCoast,
    DiffPreload,
    Wing,
    BrakeBias,
    BrakePower,
    Fuel,
    Gear,
    FinalGear,
    Abs,
    TractionControl,
    EngineLimiter,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axle {
    Front,
    Rear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Left,
    Right,
}

/// Bornes d'un réglage, dans l'unité du fichier de setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Range {
    pub min: i32,
    pub max: i32,
    pub step: i32,
}

/// Passage de l'unité du fichier à la valeur réelle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Scale {
    pub offset: f64,
    pub factor: f64,
}

/// Un réglage d'un setup, avec sa valeur telle qu'elle est dans le fichier.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Setting {
    pub id: String,
    pub kind: Kind,
    pub axle: Option<Axle>,
    pub side: Option<Side>,
    /// Nom donné par la voiture, quand le type ne suffit pas à le nommer.
    pub label: Option<String>,
    pub value: i32,
    /// Absent si la voiture ne laisse pas lire ses limites.
    pub range: Option<Range>,
    /// Présent seulement si `value` n'est pas déjà la valeur réelle.
    pub scale: Option<Scale>,
    /// Le jeu affiche des clics, pas une valeur.
    pub clicks: bool,
    /// Libellé de chaque valeur, pour les rapports et les gommes.
    pub choices: Vec<String>,
}

impl Setting {
    /// Plus petit changement possible.
    pub fn step(&self) -> i32 {
        self.range.map_or(1, |r| r.step.max(1))
    }

    /// La valeur après `steps` crans, ou `None` si elle sort des limites.
    pub fn moved(&self, steps: i32) -> Option<i32> {
        let value = self.value.checked_add(steps.checked_mul(self.step())?)?;
        self.accepts(value).then_some(value)
    }

    pub fn accepts(&self, value: i32) -> bool {
        self.range.is_none_or(|r| (r.min..=r.max).contains(&value))
    }
}

/// Pression à chaud qui donne le plus d'adhérence, en psi.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct IdealPressure {
    pub front: f32,
    pub rear: f32,
}

/// Ce que demande une gomme. Chaque valeur manque si la voiture ne la donne pas.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TyreTarget {
    pub pressure: Option<IdealPressure>,
    /// Températures à cœur, avant puis arrière, où la gomme donne presque toute
    /// son adhérence. En °C.
    pub temps: Option<[(f32, f32); 2]>,
}

/// Pourquoi un réglage cité par la voiture ne se change pas ici.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Locked {
    /// La voiture ne donne pas ses limites.
    NoLimits,
    /// Ce setup ne contient pas sa valeur.
    NotInSetup,
    /// Un seul choix possible.
    OneChoice,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LockedSetting {
    pub id: String,
    pub kind: Kind,
    pub axle: Option<Axle>,
    /// Nom donné par la voiture.
    pub label: Option<String>,
    pub why: Locked,
}

/// Un setup lu et prêt à être modifié.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Setup {
    pub settings: Vec<Setting>,
    /// Réglages que la voiture cite, mais qu'on ne peut pas changer ici.
    pub locked: Vec<LockedSetting>,
    /// Vrai si les limites viennent des fichiers de la voiture.
    pub limits_known: bool,
    pub ideal_pressure: Option<IdealPressure>,
}
