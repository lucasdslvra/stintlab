//! Assetto Corsa 1 : télémétrie en direct et lecture des fichiers du jeu.
//! Ce connecteur ne modifie jamais rien dans le dossier du jeu.

mod acd;
pub mod content;
mod ini;
mod layout;
mod setup;
mod source;
mod tyres;

pub use content::{CarFile, Install};
pub use setup::{
    change_setup, read_setup, setup_car, valid_name, CarSpec, SetupDir, SetupFile, GENERIC, LAST,
};
pub use source::AcSource;
pub use tyres::tyre_target;
