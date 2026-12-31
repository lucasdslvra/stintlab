//! Le lien avec l'extension Stream Deck : elle montre les réponses de
//! l'assistant sur ses touches, et lui pose les questions du pilote.
//!
//! L'extension se connecte à un port de ce PC, choisi par Windows et fermé au
//! réseau. Elle lit ce port et un mot de passe, neufs à chaque lancement, dans
//! le dossier de StintLab : une page web ne peut pas les connaître. Ensuite,
//! chacun envoie un message JSON par ligne.

mod package;

pub use package::{install, state, PluginState};

use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use std::{fs, thread};
use stintlab_coach::{Face, Question};

/// Lu par `plugin.mjs`.
const FILE: &str = "streamdeck.json";
/// Une ligne plus longue ne vient pas de l'extension, en octets.
const LINE: u64 = 200;
/// Une seule extension se connecte, parfois deux pendant qu'elle redémarre.
const MOST: usize = 4;
/// Temps laissé pour donner le mot de passe, ou pour lire un message.
const PATIENCE: Duration = Duration::from_secs(2);

#[derive(Serialize)]
struct Address<'a> {
    port: u16,
    token: &'a str,
}

#[derive(Deserialize)]
struct Ask {
    ask: Question,
}

#[derive(Serialize)]
struct Faces<'a> {
    faces: &'a [Face],
}

/// Ce que les touches montrent, et à qui l'envoyer.
#[derive(Default)]
struct Shown {
    line: Arc<str>,
    to: Vec<Sender<Arc<str>>>,
}

#[derive(Default)]
struct Shared {
    shown: Mutex<Shown>,
    open: AtomicUsize,
    connected: AtomicUsize,
}

impl Shared {
    fn shown(&self) -> MutexGuard<'_, Shown> {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Le lien avec l'extension. Par défaut, il n'attend personne.
#[derive(Default)]
pub struct Link {
    shared: Arc<Shared>,
    asked: Option<Receiver<Question>>,
}

impl Link {
    /// `dir` : le dossier de StintLab, où l'extension cherche l'adresse.
    pub fn open(dir: &Path) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let token = token()?;
        let address = Address {
            port: listener.local_addr()?.port(),
            token: &token,
        };
        fs::write(dir.join(FILE), serde_json::to_vec(&address)?)?;

        let shared = Arc::new(Shared::default());
        let (send, asked) = channel();
        let link = Link {
            shared: shared.clone(),
            asked: Some(asked),
        };
        thread::Builder::new()
            .name("stream-deck".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    if shared.open.fetch_add(1, Ordering::Relaxed) >= MOST {
                        shared.open.fetch_sub(1, Ordering::Relaxed);
                        continue;
                    }
                    let (shared, token, send) = (shared.clone(), token.clone(), send.clone());
                    thread::spawn(move || {
                        // Une extension qui part n'est pas un problème : elle
                        // reviendra.
                        let _ = serve(stream, &token, &shared, &send);
                        shared.open.fetch_sub(1, Ordering::Relaxed);
                    });
                }
            })?;
        Ok(link)
    }

    /// Les questions posées depuis le dernier appel.
    pub fn asked(&self) -> Vec<Question> {
        self.asked.iter().flat_map(Receiver::try_iter).collect()
    }

    pub fn connected(&self) -> bool {
        self.shared.connected.load(Ordering::Relaxed) > 0
    }

    /// Met les touches à jour. N'envoie rien si rien n'a changé.
    pub fn show(&self, faces: &[Face]) {
        let Ok(line) = serde_json::to_string(&Faces { faces }) else {
            return;
        };
        let mut shown = self.shared.shown();
        if *shown.line == *line {
            return;
        }
        let line: Arc<str> = line.into();
        shown.line = line.clone();
        shown.to.retain(|to| to.send(line.clone()).is_ok());
    }
}

fn token() -> io::Result<String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Suit une extension jusqu'à son départ.
fn serve(
    stream: TcpStream,
    token: &str,
    shared: &Shared,
    asked: &Sender<Question>,
) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(PATIENCE))?;
    stream.set_read_timeout(Some(PATIENCE))?;
    let mut lines = BufReader::new(stream.try_clone()?);
    if next(&mut lines)?.as_deref() != Some(token) {
        return Ok(());
    }
    stream.set_read_timeout(None)?;

    let (send, receive) = channel::<Arc<str>>();
    {
        let mut shown = shared.shown();
        if !shown.line.is_empty() {
            // `receive` est encore là : l'envoi ne peut pas échouer.
            let _ = send.send(shown.line.clone());
        }
        shown.to.push(send);
    }
    let mut out = stream.try_clone()?;
    thread::spawn(move || {
        for line in receive {
            if writeln!(out, "{line}").is_err() {
                // Réveille aussi la lecture, plus bas.
                let _ = out.shutdown(Shutdown::Both);
                return;
            }
        }
    });

    shared.connected.fetch_add(1, Ordering::Relaxed);
    while let Ok(Some(line)) = next(&mut lines) {
        // Une question d'une autre version de l'extension est ignorée.
        if let Ok(Ask { ask }) = serde_json::from_str(&line) {
            let _ = asked.send(ask);
        }
    }
    shared.connected.fetch_sub(1, Ordering::Relaxed);
    stream.shutdown(Shutdown::Both)
}

/// La ligne suivante. `None` à la fin, ou si elle est trop longue.
fn next(from: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut line = String::new();
    from.by_ref().take(LINE).read_line(&mut line)?;
    Ok(line.strip_suffix('\n').map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
    use stintlab_coach::Tone;

    fn until(what: impl Fn() -> bool) {
        let start = Instant::now();
        while !what() {
            assert!(start.elapsed() < PATIENCE * 2, "trop long");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn face(value: &str) -> [Face; 1] {
        [Face {
            question: Question::Fuel,
            value: value.into(),
            note: "7 tours".into(),
            tone: Tone::Plain,
        }]
    }

    fn address(dir: &Path) -> (u16, String) {
        let kept = fs::read(dir.join(FILE)).unwrap();
        let kept: serde_json::Value = serde_json::from_slice(&kept).unwrap();
        let port = kept["port"].as_u64().unwrap() as u16;
        (port, kept["token"].as_str().unwrap().into())
    }

    #[test]
    fn montre_les_touches_et_recoit_les_questions() {
        let dir = tempfile::tempdir().unwrap();
        let link = Link::open(dir.path()).unwrap();
        link.show(&face("21,4 L"));
        let (port, token) = address(dir.path());
        assert_eq!(token.len(), 32);

        let mut deck = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        writeln!(deck, "{token}").unwrap();
        let mut lines = BufReader::new(deck.try_clone().unwrap()).lines();
        let first = lines.next().unwrap().unwrap();
        assert_eq!(
            first,
            r#"{"faces":[{"question":"fuel","value":"21,4 L","note":"7 tours","tone":"plain"}]}"#
        );
        until(|| link.connected());
        link.show(&face("21,4 L"));
        link.show(&face("21,3 L"));
        let next = lines.next().unwrap().unwrap();
        assert!(next.contains("21,3 L"), "rien de nouveau, rien d'envoyé");

        writeln!(deck, r#"{{"ask":"weather"}}"#).unwrap();
        writeln!(deck, r#"{{"ask":"last_lap"}}"#).unwrap();
        let start = Instant::now();
        let mut asked = Vec::new();
        while asked.is_empty() && start.elapsed() < PATIENCE {
            asked = link.asked();
        }
        assert_eq!(asked, [Question::LastLap]);

        deck.shutdown(Shutdown::Both).unwrap();
        until(|| !link.connected());
    }

    #[test]
    fn ne_repond_pas_a_une_page_web() {
        let dir = tempfile::tempdir().unwrap();
        let link = Link::open(dir.path()).unwrap();
        link.show(&face("21,4 L"));
        let (port, _) = address(dir.path());
        for hello in ["GET / HTTP/1.1\r\nHost: localhost\r\n\r\n", "\n"] {
            let mut page = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
            page.write_all(hello.as_bytes()).unwrap();
            let mut answer = Vec::new();
            // Coupée net ou proprement : elle ne reçoit rien.
            let _ = page.read_to_end(&mut answer);
            assert!(answer.is_empty());
        }
        assert!(!link.connected());
    }
}
