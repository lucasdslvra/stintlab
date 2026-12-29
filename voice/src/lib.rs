//! La voix de Windows : hors ligne, gratuite, déjà installée.

use serde::Serialize;
use std::sync::mpsc::{channel, Sender};
use std::thread;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
}

/// Comment parler. Sans voix choisie, la première voix française.
#[derive(Debug, Clone, PartialEq)]
pub struct Tone {
    pub voice: Option<String>,
    /// 1 est la vitesse normale.
    pub rate: f32,
    /// De 0 à 1.
    pub volume: f32,
}

#[cfg_attr(not(windows), allow(dead_code))]
enum Order {
    Say(String),
    Tone(Tone),
    Hush,
}

/// Parle dans son propre thread : dire une phrase ne bloque jamais l'appelant.
#[derive(Clone)]
pub struct Voice(Option<Sender<Order>>);

impl Voice {
    pub fn start(tone: Tone) -> Self {
        let (send, orders) = channel();
        let started = thread::Builder::new()
            .name("voix".into())
            .spawn(move || imp::run(orders, tone));
        Voice(started.is_ok().then_some(send))
    }

    /// Une voix qui ne dit rien, pour les tests.
    pub fn silent() -> Self {
        Voice(None)
    }

    pub fn say(&self, text: &str) {
        self.order(Order::Say(text.into()));
    }

    pub fn set_tone(&self, tone: Tone) {
        self.order(Order::Tone(tone));
    }

    /// Coupe la phrase en cours.
    pub fn hush(&self) {
        self.order(Order::Hush);
    }

    fn order(&self, order: Order) {
        if let Some(send) = &self.0 {
            // Échoue seulement si le thread de la voix s'est arrêté.
            let _ = send.send(order);
        }
    }
}

/// Voix françaises installées. Vide s'il n'y en a aucune : une voix d'une autre
/// langue lirait le français de travers.
pub fn voices() -> Vec<VoiceInfo> {
    imp::voices().unwrap_or_default()
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::sync::mpsc::Receiver;
    use windows::core::{Result, HSTRING};
    use windows::Media::Core::MediaSource;
    use windows::Media::Playback::MediaPlayer;
    use windows::Media::SpeechSynthesis::{SpeechSynthesizer, VoiceInformation};

    fn french() -> Result<Vec<VoiceInformation>> {
        let all = SpeechSynthesizer::AllVoices()?;
        let is_french = |v: &VoiceInformation| {
            v.Language()
                .is_ok_and(|l| l.to_string().to_lowercase().starts_with("fr"))
        };
        Ok(all.into_iter().filter(is_french).collect())
    }

    pub fn voices() -> Result<Vec<VoiceInfo>> {
        french()?
            .iter()
            .map(|v| {
                Ok(VoiceInfo {
                    id: v.Id()?.to_string(),
                    name: v.DisplayName()?.to_string(),
                })
            })
            .collect()
    }

    struct Speaker {
        synth: SpeechSynthesizer,
        player: MediaPlayer,
        /// Faux tant qu'aucune voix française n'est installée.
        ready: bool,
    }

    impl Speaker {
        fn new() -> Result<Self> {
            let player = MediaPlayer::new()?;
            // Sinon, les touches multimédia du clavier piloteraient la voix.
            player.CommandManager()?.SetIsEnabled(false)?;
            Ok(Speaker {
                synth: SpeechSynthesizer::new()?,
                player,
                ready: false,
            })
        }

        fn set(&mut self, tone: &Tone) -> Result<()> {
            let voices = french()?;
            let wanted = voices
                .iter()
                .find(|v| tone.voice.is_some() && v.Id().ok().map(|i| i.to_string()) == tone.voice);
            let voice = wanted.or(voices.first());
            self.ready = voice.is_some();
            if let Some(voice) = voice {
                self.synth.SetVoice(voice)?;
            }
            let options = self.synth.Options()?;
            options.SetSpeakingRate(f64::from(tone.rate.clamp(0.5, 2.0)))?;
            self.player
                .SetVolume(f64::from(tone.volume.clamp(0.0, 1.0)))
        }

        fn say(&self, text: &str) -> Result<()> {
            let stream = self
                .synth
                .SynthesizeTextToStreamAsync(&HSTRING::from(text))?
                .join()?;
            let source = MediaSource::CreateFromStream(&stream, &stream.ContentType()?)?;
            self.player.SetSource(&source)?;
            self.player.Play()
        }
    }

    pub fn run(orders: Receiver<Order>, mut tone: Tone) {
        let Ok(mut speaker) = Speaker::new() else {
            return;
        };
        let _ = speaker.set(&tone);
        // Une phrase ratée n'arrête pas les suivantes.
        for order in orders {
            let _ = match order {
                Order::Tone(new) => {
                    tone = new;
                    speaker.set(&tone)
                }
                Order::Hush => speaker.player.Pause(),
                Order::Say(text) => {
                    // La voix a pu être installée depuis.
                    if !speaker.ready {
                        let _ = speaker.set(&tone);
                    }
                    if speaker.ready {
                        speaker.say(&text)
                    } else {
                        Ok(())
                    }
                }
            };
        }
    }
}

/// Ailleurs que sous Windows, l'assistant reste muet.
#[cfg(not(windows))]
mod imp {
    use super::*;
    use std::sync::mpsc::Receiver;

    pub fn voices() -> Option<Vec<VoiceInfo>> {
        None
    }

    pub fn run(orders: Receiver<Order>, _: Tone) {
        for _ in orders {}
    }
}
