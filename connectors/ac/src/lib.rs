//! Assetto Corsa 1 : télémétrie en direct et lecture des fichiers du jeu.
//! Ce connecteur ne modifie aucun fichier du jeu. Il y ajoute seulement son
//! module spotter, quand le pilote le demande.

mod acd;
pub mod content;
mod ini;
mod layout;
mod setup;
mod source;
mod spotter;
mod supplies;
mod tyres;

pub use content::{CarFile, Install};
pub use setup::{
    change_setup, read_setup, setup_car, valid_name, CarSpec, SetupDir, SetupFile, GENERIC, LAST,
};
pub use source::AcSource;
pub use spotter::SpotterState;
pub use tyres::tyre_target;
