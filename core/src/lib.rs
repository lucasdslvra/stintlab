//! Modèle commun à tous les jeux : une image de télémétrie, un tour, un stint.
//! Rien ici ne dépend d'Assetto Corsa ni de Windows.

mod feeling;
mod frame;
mod lap;
mod recorder;
pub mod setup;
mod track;
mod traffic;

pub use feeling::Feeling;
pub use frame::{CarLook, Flag, Frame, GameStatus, SessionInfo, SessionKind, Tyre};
pub use lap::{Channel, Lap, LapStatus, Sample, Weather, CHANNELS};
pub use recorder::{
    LapView, Recorder, StintState, StintView, DEFAULT_TARGET_LAPS, DEFAULT_WARM_UP, MAX_TYRES_OUT,
};
pub use setup::{Setting, Setup};
pub use track::{Point, Section, TrackMap};
pub use traffic::{Physics, Rival, Supplies, Traffic};

/// Une source de télémétrie : le jeu, ou la démonstration.
pub trait Source: Send {
    /// Dernière image disponible, ou `None` si rien de nouveau n'est arrivé.
    fn poll(&mut self) -> Option<Frame>;
    /// Voiture, circuit et séance en cours, ou `None` si le jeu n'est pas là.
    fn session(&mut self) -> Option<SessionInfo>;
    /// Livrée et gomme du moment.
    fn look(&mut self) -> CarLook {
        CarLook::default()
    }
    /// Les voitures autour, si elles ont bougé depuis la dernière lecture.
    fn traffic(&mut self) -> Option<Traffic> {
        None
    }
    /// L'essence et les pneus de chaque voiture, joueur compris, s'ils sont connus
    /// et ont changé depuis la dernière lecture.
    fn supplies(&mut self) -> Vec<Supplies> {
        Vec::new()
    }
    /// Prévient d'un changement de setup. Seule la démonstration en tient
    /// compte : dans un vrai jeu, c'est le pilote qui le charge.
    fn setup_changed(&mut self, _setup: &Setup) {}
}
