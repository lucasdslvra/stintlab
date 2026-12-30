//! Fait sortir le son. À part du calcul des phrases, qui prend jusqu'à une
//! seconde : un appel du spotter ne peut pas attendre.

use crate::system::Player;
use crate::Clip;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender};
use std::thread;
use std::time::{Duration, Instant};

pub enum Sound {
    Volume(f32),
    Say(Clip),
    /// Garde une phrase sous la main.
    Keep(String, Clip),
    Forget,
    /// Dit une phrase gardée, en coupant celle en cours.
    Call(String),
    Stop,
}

#[derive(Clone)]
pub struct Play(Sender<Sound>);

impl Play {
    /// `None` si Windows ne donne pas de sortie son.
    pub fn start() -> Option<Self> {
        let (send, sounds) = channel();
        thread::Builder::new()
            .name("son".into())
            .spawn(move || {
                let Some(player) = Player::new() else {
                    return;
                };
                let mut desk = Desk::default();
                for sound in sounds {
                    if matches!(sound, Sound::Stop) {
                        player.stop();
                    }
                    if let Some(clip) = desk.obey(sound, Instant::now()) {
                        player.play(&clip, desk.volume);
                    }
                }
            })
            .ok()?;
        Some(Play(send))
    }

    pub fn order(&self, sound: Sound) {
        // Échoue seulement si aucun son ne peut sortir.
        let _ = self.0.send(sound);
    }
}

/// Décide quel son doit sortir.
#[derive(Default)]
struct Desk {
    volume: f32,
    kept: HashMap<String, Clip>,
    /// Un appel est en cours jusque-là.
    calling: Option<Instant>,
}

impl Desk {
    fn obey(&mut self, sound: Sound, now: Instant) -> Option<Clip> {
        match sound {
            Sound::Volume(v) => self.volume = v,
            Sound::Keep(text, clip) => {
                self.kept.insert(text, clip);
            }
            Sound::Forget => self.kept.clear(),
            Sound::Stop => self.calling = None,
            // Une phrase calculée trop tard ne coupe pas le spotter.
            Sound::Say(clip) if self.calling.is_none_or(|end| now >= end) => return Some(clip),
            Sound::Say(_) => {}
            Sound::Call(text) => {
                let clip = self.kept.get(&text)?.clone();
                let length = Duration::from_millis(u64::from(clip.duration_ms()));
                self.calling = Some(now + length);
                return Some(clip);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(seconds: usize) -> Clip {
        Clip {
            rate: 10,
            samples: vec![0.5; seconds * 10],
        }
    }

    #[test]
    fn un_appel_passe_avant_tout() {
        let mut desk = Desk::default();
        let now = Instant::now();
        let call = || Sound::Call("À gauche.".into());
        assert!(desk.obey(call(), now).is_none(), "pas encore calculée");
        desk.obey(Sound::Keep("À gauche.".into(), clip(1)), now);
        assert_eq!(desk.obey(Sound::Say(clip(5)), now), Some(clip(5)));
        assert_eq!(desk.obey(call(), now), Some(clip(1)), "coupe la phrase");
        assert!(desk.obey(Sound::Say(clip(5)), now).is_none());
        let later = now + Duration::from_millis(1_100);
        assert!(desk.obey(Sound::Say(clip(5)), later).is_some());
        assert_eq!(desk.obey(call(), later), Some(clip(1)), "gardée");
        desk.obey(Sound::Forget, later);
        assert!(desk.obey(call(), later).is_none());
    }
}
