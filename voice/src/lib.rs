//! La voix de l'assistant : naturelle si elle est installée, sinon celle de
//! Windows. Toujours hors ligne et gratuite.

mod clip;
pub mod natural;
mod radio;
mod system;

pub use clip::Clip;

use natural::Natural;
use serde::Serialize;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::thread;
use system::{Player, System};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    pub natural: bool,
}

/// Comment parler.
#[derive(Debug, Clone, PartialEq)]
pub struct Tone {
    /// Sans choix, ou si elle n'est plus là : la première de [`voices`].
    pub voice: Option<String>,
    /// 1 est la vitesse normale.
    pub rate: f32,
    /// De 0 à 1.
    pub volume: f32,
    pub radio: bool,
}

/// Voix françaises utilisables, la meilleure d'abord.
pub fn voices(dir: &Path) -> Vec<VoiceInfo> {
    let mut all = natural::voices(dir);
    all.extend(system::voices());
    all
}

enum Order {
    Prepare(String),
    Say(String),
    Tone(Tone),
    Hush,
}

/// Parle dans son propre thread : dire une phrase ne bloque jamais l'appelant.
#[derive(Clone)]
pub struct Voice(Option<Sender<Order>>);

impl Voice {
    /// `dir` : le dossier des voix naturelles.
    pub fn start(tone: Tone, dir: PathBuf) -> Self {
        let (send, orders) = channel();
        let started = thread::Builder::new().name("voix".into()).spawn(move || {
            if let Some(player) = Player::new() {
                Speaker::new(tone, dir, player).run(orders);
            }
        });
        Voice(started.is_ok().then_some(send))
    }

    /// Une voix qui ne dit rien, pour les tests.
    pub fn silent() -> Self {
        Voice(None)
    }

    /// Calcule une phrase d'avance, pour qu'elle parte sans attendre.
    pub fn prepare(&self, text: String) {
        self.order(Order::Prepare(text));
    }

    pub fn say(&self, text: &str) {
        self.order(Order::Say(text.into()));
    }

    /// Relit aussi les voix installées.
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

enum Engine {
    Natural(Natural),
    System(System),
}

/// Phrases gardées d'avance. Les plus anciennes ne seront sans doute jamais dites.
const AHEAD: usize = 6;

struct Speaker {
    tone: Tone,
    dir: PathBuf,
    player: Player,
    /// `None` tant qu'aucune voix française n'est installée.
    engine: Option<Engine>,
    todo: VecDeque<String>,
    ready: VecDeque<(String, Clip)>,
}

impl Speaker {
    fn new(tone: Tone, dir: PathBuf, player: Player) -> Self {
        let mut speaker = Speaker {
            tone,
            dir,
            player,
            engine: None,
            todo: VecDeque::new(),
            ready: VecDeque::new(),
        };
        speaker.load();
        speaker
    }

    fn load(&mut self) {
        let all = voices(&self.dir);
        let wanted = all.iter().find(|v| Some(&v.id) == self.tone.voice.as_ref());
        let Some(voice) = wanted.or(all.first()) else {
            self.engine = None;
            return;
        };
        // Changer de voix naturelle ne demande pas de relire tout le modèle.
        if let Some(Engine::Natural(n)) = &mut self.engine {
            if n.set_voice(&voice.id) {
                return;
            }
        }
        self.engine = if voice.natural {
            Natural::load(&self.dir, &voice.id).map(Engine::Natural)
        } else {
            System::load(&voice.id).map(Engine::System)
        };
    }

    fn run(mut self, orders: Receiver<Order>) {
        loop {
            // Les phrases d'avance se calculent quand rien d'autre n'attend.
            let order = if self.todo.is_empty() {
                orders.recv().map_err(|_| TryRecvError::Disconnected)
            } else {
                orders.try_recv()
            };
            match order {
                Ok(order) => self.obey(order),
                Err(TryRecvError::Empty) => self.prepare_one(),
                Err(TryRecvError::Disconnected) => return,
            }
        }
    }

    fn obey(&mut self, order: Order) {
        match order {
            Order::Prepare(text) => {
                self.todo.push_back(text);
                if self.todo.len() > AHEAD {
                    self.todo.pop_front();
                }
            }
            Order::Say(text) => {
                self.todo.retain(|t| *t != text);
                let ready = self.ready.iter().position(|(t, _)| *t == text);
                let clip = match ready.and_then(|i| self.ready.remove(i)) {
                    Some((_, clip)) => Some(clip),
                    None => self.render(&text),
                };
                if let Some(clip) = clip {
                    self.player.play(&clip, self.tone.volume);
                }
            }
            Order::Tone(tone) => {
                self.tone = tone;
                self.ready.clear();
                self.load();
            }
            Order::Hush => {
                self.todo.clear();
                self.player.stop();
            }
        }
    }

    fn prepare_one(&mut self) {
        let Some(text) = self.todo.pop_front() else {
            return;
        };
        if let Some(clip) = self.render(&text) {
            self.ready.push_back((text, clip));
            if self.ready.len() > AHEAD {
                self.ready.pop_front();
            }
        }
    }

    fn render(&mut self, text: &str) -> Option<Clip> {
        // Une voix a pu être installée dans Windows depuis.
        if self.engine.is_none() {
            self.load();
        }
        let rate = self.tone.rate.clamp(0.5, 2.0);
        let clip = match self.engine.as_ref()? {
            Engine::Natural(n) => n.render(text, rate),
            Engine::System(s) => s.render(text, rate),
        }?
        .trim();
        Some(if self.tone.radio {
            radio::radio(clip)
        } else {
            clip.level()
        })
    }
}
