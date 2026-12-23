//! Assetto Corsa 1 : télémétrie en direct et lecture des fichiers du jeu.
//! Ce connecteur ne modifie jamais rien dans le dossier du jeu.

pub mod content;
mod layout;
mod source;

pub use content::Install;
pub use source::AcSource;
