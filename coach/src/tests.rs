use super::answers::UNKNOWN;
use super::*;
use crate::{Family, Talk, Verdict};

/// Un jeu simulé, une image toutes les 20 ms : freinages et virages au milieu
/// de chaque tiers du tour, le reste en ligne droite.
struct Game {
    f: Frame,
    now: u64,
    coach: Coach,
    said: Vec<Said>,
    /// L'assistant a-t-il parlé dans un virage ?
    in_corner: bool,
    progress: Progress,
}

fn turning(pos: f32) -> bool {
    (0.4..0.6).contains(&(pos * 3.0).fract())
}

impl Game {
    /// Pose une question, et rend la réponse.
    fn ask(&mut self, question: Question) -> String {
        self.coach.ask(self.now, question);
        for _ in 0..500 {
            self.now += 20;
            let said = self.coach.frame(self.now, &self.f, self.progress);
            if let Some(said) = said.filter(|s| s.id == question.id()) {
                return said.text;
            }
        }
        panic!("pas de réponse à {question:?}");
    }

    fn new(kind: SessionKind, opening: Opening) -> Self {
        let mut coach = Coach::new(Config::default());
        coach.open(opening);
        Game {
            f: Frame {
                status: GameStatus::Live,
                kind,
                speed: 150.0,
                fuel: 60.0,
                road_temp: 28.0,
                ..Default::default()
            },
            now: 1_000,
            coach,
            said: Vec::new(),
            in_corner: false,
            progress: Progress {
                target: 5,
                ..Default::default()
            },
        }
    }

    fn lap(&mut self, ms: i32) -> Vec<&'static str> {
        self.lap_with(ms, |_| {})
    }

    /// Rend les numéros des phrases dites pendant ce tour.
    fn lap_with(&mut self, ms: i32, tweak: impl Fn(&mut Frame)) -> Vec<&'static str> {
        let from = self.said.len();
        for t in (0..ms).step_by(20) {
            self.f.current_ms = t;
            self.f.pos = t as f32 / ms as f32;
            let sector = (self.f.pos * 3.0) as u32;
            if sector > self.f.sector {
                self.f.last_sector_ms = ms / 3;
            }
            self.f.sector = sector;
            self.f.acc_g[0] = if turning(self.f.pos) { 1.5 } else { 0.0 };
            self.f.fuel -= 3.0 * 20.0 / ms as f32;
            let mut f = self.f;
            tweak(&mut f);
            self.now += 20;
            if let Some(said) = self.coach.frame(self.now, &f, self.progress) {
                self.in_corner |= turning(f.pos);
                self.said.push(said);
            }
            thread::yield_now();
        }
        self.f.completed_laps += 1;
        self.f.last_ms = ms;
        self.said[from..].iter().map(|s| s.id).collect()
    }
}

fn opening(best_ms: Option<i32>) -> Opening {
    Opening {
        car: "BMW".into(),
        track: "Mugello".into(),
        best_ms,
        ..Default::default()
    }
}

fn practice() -> Game {
    Game::new(SessionKind::Practice, opening(None))
}

#[test]
fn salue_puis_annonce_les_chronos() {
    let mut g = practice();
    assert_eq!(g.lap(90_000)[..2], ["D1", "D2"]);
    assert!(g.lap(89_500).contains(&"C1"));
    assert!(g.lap(90_200).contains(&"C2"), "le tour en 89,5");
    assert!(g.lap(89_600).contains(&"C4"));
    assert!(!g.in_corner);
}

#[test]
fn annonce_un_record_et_la_seconde_franchie() {
    let mut g = Game::new(SessionKind::Practice, opening(Some(90_300)));
    assert!(g.lap(90_100).contains(&"D3"));
    assert!(g.lap(89_800).contains(&"C3"));
    let text = |g: &Game, id| g.said.iter().rfind(|s| s.id == id).map(|s| s.text.clone());
    assert!(text(&g, "C3").unwrap().contains("2 dixièmes"));
    assert!(g.lap(91_000).contains(&"C18"));
    assert!(text(&g, "C18").unwrap().contains("la minute 30"));
}

/// Une voiture reste à gauche dans le deuxième tiers du tour, virage compris.
fn duel(muted: Vec<Family>) -> (Vec<Said>, bool) {
    let mut coach = Coach::new(Config {
        muted,
        ..Default::default()
    });
    coach.open(opening(None));
    let (mut said, mut cut) = (Vec::new(), false);
    let mut free_at = 0;
    for t in (0..90_000).step_by(20) {
        let pos = t as f32 / 90_000.0;
        let f = Frame {
            status: GameStatus::Live,
            kind: SessionKind::Practice,
            speed: 150.0,
            pos,
            current_ms: t,
            acc_g: [if turning(pos) { 1.5 } else { 0.0 }, 0.0, 0.0],
            ..Default::default()
        };
        let car = |id, z| stintlab_core::Rival {
            id,
            world: [t as f32 / 24.0, 0.0, z],
            speed: 150.0,
            pos,
            ..Default::default()
        };
        let beside = (0.4..0.6).contains(&pos);
        coach.see(Traffic {
            me: car(0, 0.0),
            others: vec![car(1, if beside { -3.0 } else { -30.0 })],
            length: 3_750.0,
        });
        let now = 1_000 + t as u64;
        if let Some(s) = coach.frame(now, &f, Progress::default()) {
            assert!(s.urgent || now >= free_at, "{s:?}");
            cut |= s.urgent && turning(pos);
            free_at = now + u64::from(crate::duration_ms(&s.text));
            said.push(s);
        }
    }
    (said, cut)
}

#[test]
fn le_spotter_parle_meme_en_virage() {
    let (said, in_corner) = duel(Vec::new());
    let from = said.iter().position(|s| s.id == "G1").unwrap();
    let to = said.iter().position(|s| s.id == "G7").unwrap();
    assert!(in_corner);
    assert!(said[from..=to].iter().all(|s| s.urgent), "lui seul parle");

    let (said, _) = duel(vec![Family::Spotter]);
    assert!(!said.is_empty() && said.iter().all(|s| !s.urgent));
}

#[test]
fn se_tait_en_virage_et_ne_se_coupe_pas() {
    let mut g = practice();
    let mut free_at = 0;
    for i in 0..12 {
        let before = g.said.len();
        g.lap(90_000 + 137 * (i % 4));
        assert!(!g.in_corner);
        assert!(g.said.len() > before, "il parle à chaque tour");
    }
    // Aucune phrase ne commence avant la fin de la précédente.
    let mut q = Queue::default();
    q.push(0, "C6", &[]);
    q.push(0, "C1", &["une 30, 0".into()]);
    for now in (0..20_000).step_by(10) {
        if let Some((_, text)) = q.next(now, Some(u32::MAX), 1.0, |_| true) {
            assert!(now >= free_at);
            free_at = now + u64::from(crate::duration_ms(&text));
        }
    }
    assert!(q.waiting.is_empty());
}

#[test]
fn attend_que_la_phrase_tienne_avant_le_virage() {
    let mut q = Queue::default();
    q.push(0, "C6", &[]);
    assert!(q.next(10, Some(500), 1.0, |_| true).is_none());
    assert!(q.next(10, None, 1.0, |_| true).is_none());
    assert!(q.next(10, Some(9_000), 1.0, |_| true).is_some());
    q.push(20_000, "C6", &[]);
    assert!(
        q.next(40_001, Some(9_000), 1.0, |_| true).is_none(),
        "périmée"
    );
}

#[test]
fn compte_le_temps_de_calcul_de_la_voix() {
    let mut q = Queue {
        render_ms: 1_500,
        ..Default::default()
    };
    q.push(0, "C6", &[]);
    assert_eq!(q.drafts.len(), 1);
    let window = Some(crate::duration_ms(&q.drafts[0]) + 100);
    assert!(
        q.next(10, window, 1.0, |_| true).is_none(),
        "pas encore prête"
    );
    assert!(q.next(1_500, window, 1.0, |_| true).is_some());
}

#[test]
fn ecarte_un_tour_hors_piste() {
    let mut g = practice();
    g.lap(90_000);
    let wide = |f: &mut Frame| f.tyres_out = if (0.70..0.72).contains(&f.pos) { 4 } else { 0 };
    let said = g.lap_with(90_000, wide);
    assert_eq!(said.iter().filter(|id| **id == "C11").count(), 1);
    assert!(!g.lap(90_000).contains(&"C4"), "pas de chrono pour ce tour");
}

#[test]
fn compte_l_essence() {
    let mut g = practice();
    g.f.fuel = 27.5;
    let said: Vec<_> = (0..9).flat_map(|_| g.lap(90_000)).collect();
    let fuel: Vec<_> = said.into_iter().filter(|id| id.starts_with('E')).collect();
    assert_eq!(fuel, ["E2", "E1", "E2", "E3", "E3", "E4"]);
}

#[test]
fn ne_parle_pas_d_essence_si_elle_ne_baisse_pas() {
    let mut g = practice();
    for _ in 0..4 {
        let said = g.lap_with(90_000, |f| f.fuel = 5.0);
        assert!(said.iter().all(|id| !id.starts_with('E')), "{said:?}");
    }
}

#[test]
fn prevoit_l_essence_de_la_course() {
    let mut g = Game::new(SessionKind::Race, opening(None));
    (g.f.race_laps, g.f.fuel) = (10, 29.7);
    let said: Vec<_> = (0..5).flat_map(|_| g.lap(90_000)).collect();
    assert!(said.contains(&"E6") && said.contains(&"E7"), "{said:?}");
    assert!(
        !said.iter().any(|id| id.starts_with('S')),
        "pas d'essai en course"
    );

    let mut g = Game::new(SessionKind::Race, opening(None));
    (g.f.race_laps, g.f.fuel) = (10, 40.0);
    let said: Vec<_> = (0..10).flat_map(|_| g.lap(90_000)).collect();
    assert!(said.contains(&"E5") && !said.contains(&"E6"), "{said:?}");
    assert!(!said.contains(&"E3") && !said.contains(&"E4"), "{said:?}");
}

#[test]
fn respecte_les_choix_du_pilote() {
    let quiet = |config: Config| {
        let mut g = practice();
        g.coach.configure(config, 1.0, 0);
        (0..4).flat_map(|_| g.lap(90_000)).collect::<Vec<_>>()
    };
    let off = Config {
        on: false,
        ..Default::default()
    };
    assert!(quiet(off).is_empty());
    let essential = Config {
        talk: Talk::Essential,
        ..Default::default()
    };
    assert!(quiet(essential).is_empty());
    let muted = Config {
        muted: vec![Family::Lap],
        ..Default::default()
    };
    assert!(quiet(muted).iter().all(|id| !id.starts_with('C')));
}

#[test]
fn suit_l_essai_de_setup() {
    let mut g = practice();
    g.coach.new_stint(Some("essai".into()), Change::New);
    g.progress.target = 3;
    let mut said = g.lap(90_000);
    for valid in 1..=3 {
        g.progress.valid = valid;
        g.progress.done = valid == 3;
        said.extend(g.lap(90_000));
    }
    let trial: Vec<_> = said.into_iter().filter(|id| id.starts_with('S')).collect();
    assert_eq!(trial, ["S1", "S2", "S2", "S4", "S9"]);
}

#[test]
fn signale_la_perte_du_jeu_une_seule_fois() {
    let mut g = practice();
    g.lap(90_000);
    let now = g.now;
    assert!(g.coach.silence(now + 5_000).is_none());
    assert_eq!(g.coach.silence(now + 30_000).unwrap().id, "X2");
    assert!(g.coach.silence(now + 60_000).is_none());
    g.now = now + 60_000;
    assert!(g.lap(90_000).contains(&"X3"));
}

#[test]
fn donne_le_nom_de_la_seconde() {
    assert_eq!(milestone(108_200, 107_900).as_deref(), Some("la minute 48"));
    assert_eq!(milestone(107_800, 107_300), None);
    assert_eq!(
        milestone(59_100, 58_900).as_deref(),
        Some("les 59 secondes")
    );
    assert_eq!(milestone(60_100, 59_900).as_deref(), Some("la minute"));
}

#[test]
fn previent_du_virage_ou_le_pilote_sort_souvent() {
    let mut g = practice();
    g.lap(90_000);
    g.coach.places = vec![Place {
        at: "au virage 6".into(),
        name: "Virage 6".into(),
        apex: 0.5,
        start: 0.45,
        end: 0.55,
    }];
    let wide = |f: &mut Frame| f.tyres_out = if (0.53..0.54).contains(&f.pos) { 4 } else { 0 };
    assert!(!g.lap_with(90_000, wide).contains(&"V15"));
    assert!(g.lap_with(90_000, wide).contains(&"V15"));
    let from = g.said.len();
    assert!(g.lap(90_000).contains(&"V16"));
    assert!(g.said[from..]
        .iter()
        .any(|s| s.text.contains("au virage 6")));
    assert!(!g.lap(90_000).contains(&"V16"), "une seule fois");
}

#[test]
fn demande_un_bilan_par_arret_au_stand() {
    let mut g = practice();
    let stop = |g: &mut Game| {
        g.now += 2_000;
        let f = Frame {
            in_pit: true,
            speed: 0.0,
            ..g.f
        };
        for _ in 0..2 {
            g.now += 2_000;
            g.coach.frame(g.now, &f, g.progress);
        }
        g.coach.wants_debrief()
    };
    assert!(!stop(&mut g), "il n'a pas encore roulé");
    let mut g = practice();
    g.lap(90_000);
    g.lap(90_000);
    assert!(stop(&mut g));
    assert!(!stop(&mut g), "déjà fait");

    let mut g = Game::new(SessionKind::Race, opening(None));
    g.lap(90_000);
    g.lap(90_000);
    assert!(!stop(&mut g), "pas pendant une course");
}

#[test]
fn suit_la_course() {
    let mut g = Game::new(SessionKind::Race, opening(None));
    (g.f.race_laps, g.f.cars, g.f.position) = (4, 12, 5);
    let mut said = g.lap(90_000);
    said.extend(g.lap(90_000));
    g.f.position = 4;
    (0..3).for_each(|_| said.extend(g.lap(90_000)));
    let race: Vec<_> = said.into_iter().filter(|id| id.starts_with('R')).collect();
    assert_eq!(race, ["R2", "R7", "R3", "R9", "R22", "R23"]);
}

#[test]
fn tait_les_drapeaux_tant_qu_ils_ne_sont_pas_confirmes() {
    let flags = |unproven| {
        let mut g = practice();
        let config = Config {
            unproven,
            ..Default::default()
        };
        g.coach.configure(config, 1.0, 0);
        let yellow = |f: &mut Frame| {
            if (0.2..0.35).contains(&f.pos) {
                f.flag = stintlab_core::Flag::Yellow;
            }
        };
        let said = g.lap_with(90_000, yellow);
        said.contains(&"A1")
    };
    assert!(!flags(false));
    assert!(flags(true));
}

#[test]
fn rassure_apres_un_arret_en_piste() {
    let mut g = practice();
    g.lap(90_000);
    let stopped = |f: &mut Frame| {
        if (0.7..0.8).contains(&f.pos) {
            f.speed = 0.0;
        }
    };
    let said = g.lap_with(90_000, stopped);
    assert_eq!(said.iter().filter(|id| **id == "A12").count(), 1);
}

#[test]
fn donne_le_verdict_de_l_essai() {
    let mut g = practice();
    let run = |g: &mut Game, valid| {
        g.progress.valid = valid;
        g.lap(90_000);
        g.coach.wants_trial()
    };
    run(&mut g, 0);
    assert!(!run(&mut g, 3), "aucun nouveau setup");
    g.coach.new_stint(None, Change::Back);
    assert!(!run(&mut g, 0));
    assert!(!run(&mut g, 2));
    assert!(run(&mut g, 3));
    assert!(!g.coach.wants_trial(), "une seule fois");

    let trial = Trial {
        verdict: Verdict::Better(240),
        corner: None,
    };
    g.coach.trial_news(&trial);
    g.lap(90_000);
    let heard: Vec<_> = g.said.iter().map(|s| s.id).collect();
    assert!(heard.contains(&"T42") && !heard.contains(&"S1"));
    let said = g.said.iter().find(|s| s.id == "S5").unwrap();
    assert!(said.text.contains("2 dixièmes"), "{}", said.text);
}

#[test]
fn annonce_l_arret_au_lieu_de_compter_les_tours() {
    let mut g = Game::new(SessionKind::Race, opening(None));
    g.f.race_laps = 20;
    g.f.fuel = 25.0;
    let laps: Vec<_> = (0..8).map(|_| g.lap(90_000)).collect();
    let when = |id| laps.iter().position(|l| l.contains(&id));
    // De quoi faire 8 tours : deux tours avant, puis pendant le dernier.
    assert_eq!((when("R11"), when("R12")), (Some(6), Some(7)));
    assert!(when("E9").is_some());
    assert_eq!(when("E3").or(when("E4")), None);
}

#[test]
fn repond_aux_questions_en_course() {
    let mut g = Game::new(SessionKind::Race, opening(None));
    (g.f.race_laps, g.f.cars, g.f.position) = (12, 20, 4);
    (g.f.air_temp, g.f.grip, g.f.fuel) = (24.0, 0.98, 61.5);
    for (i, t) in g.f.tyres.iter_mut().enumerate() {
        (t.core, t.pressure) = if i < 2 { (88.0, 27.0) } else { (92.0, 26.5) };
    }
    assert_eq!(g.ask(Question::Fuel), "61 litres.");
    assert_eq!(g.ask(Question::Losing), UNKNOWN);
    for ms in [90_000, 89_400, 90_000, 90_000] {
        g.lap(ms);
    }
    g.f.pos = 0.0;
    assert_eq!(
        g.ask(Question::Summary),
        "Quatrième, encore 8 tours, essence pour 16 tours."
    );
    assert_eq!(
        g.ask(Question::LastLap),
        "une 30, 0, à 6 dixièmes de ton meilleur."
    );
    assert_eq!(g.ask(Question::BestLap), "une 29, 4, au tour 2.");
    assert_eq!(g.ask(Question::Fuel), "49 litres, 16 tours.");
    assert_eq!(g.ask(Question::Finish), "Oui, avec 8 tours de marge.");
    assert_eq!(g.ask(Question::Left), "Encore 8 tours.");
    assert_eq!(g.ask(Question::Place), "Quatrième sur 20.");
    assert_eq!(g.ask(Question::Stop), "Aucun arrêt prévu.");
    assert!(g.ask(Question::Window).starts_with("Choisis d'abord"));
    assert_eq!(g.ask(Question::Brakes), UNKNOWN);
    assert_eq!(g.ask(Question::Gaps), UNKNOWN);
    assert_eq!(
        g.ask(Question::Tyres),
        "Avant 88 degrés, arrière 92. Pressions 27 et 26,5."
    );
    let track = "Piste 28 degrés, air 24, adhérence 98 pour cent.";
    assert_eq!(g.ask(Question::Track), track);
    assert_eq!(g.ask(Question::Repeat), track);

    g.f.fuel = 20.0;
    assert_eq!(g.ask(Question::Finish), "Non, il manque 6 litres.");
    g.lap(90_000);
    g.f.pos = 0.0;
    assert_eq!(g.ask(Question::Stop), "Arrêt dans 5 tours, essence.");
}

#[test]
fn compte_l_essence_d_une_course_a_la_duree() {
    let mut g = Game::new(SessionKind::Race, opening(None));
    g.f.timed_race = true;
    (0..3).for_each(|_| drop(g.lap(90_000)));
    g.f.pos = 0.5;
    // 4 minutes à 1:30 le tour : il finira le troisième tour après celui-ci.
    g.coach.left = Some(240_000);
    let left = g.coach.distance(&g.f);
    assert_eq!(left, Some(3.5));
}

#[test]
fn dit_ou_le_pilote_perd() {
    let mut g = practice();
    let corner = |n: u32, start: f32| Place {
        at: format!("au virage {n}"),
        name: format!("Virage {n}"),
        apex: start + 0.05,
        start,
        end: start + 0.1,
    };
    g.coach.losses = Some(vec![(corner(7, 0.6), 310.0), (corner(2, 0.2), 90.0)]);
    let text = "Virage 7, 3 dixièmes. Puis virage 2, 1 dixième.";
    assert_eq!(g.ask(Question::Losing), text);
    g.coach.losses = Some(vec![(corner(7, 0.6), 30.0)]);
    assert!(g.ask(Question::Losing).starts_with("Rien de net"));

    assert_eq!(g.ask(Question::Mark), "Noté, à 0 pour cent du tour.");
    g.coach.places = vec![corner(2, 0.2), corner(7, 0.6)];
    for (pos, name) in [(0.1, 7), (0.25, 2), (0.55, 2), (0.65, 7)] {
        g.f.pos = pos;
        g.coach.frame(g.now, &g.f, g.progress);
        assert_eq!(g.ask(Question::Mark), format!("Noté, virage {name}."));
    }
    // L'endroit est celui de l'appui, pas celui de la réponse.
    g.coach.ask(g.now, Question::Mark);
    g.f.pos = 0.25;
    g.now += 60_000;
    assert_eq!(g.coach.marked, "Noté, virage 7.");
}

#[test]
fn se_tait_et_reparle_a_la_demande() {
    let mut g = practice();
    g.lap(90_000);
    assert_eq!(g.ask(Question::Hush), "D'accord, je me tais.");
    assert!(g.lap(90_000).is_empty());
    // Il répond quand même.
    assert!(g.ask(Question::LastLap).starts_with("une 30"));
    // Changer un réglage ne le réveille pas, le rallumer oui.
    g.coach.configure(Config::default(), 1.0, 0);
    assert!(g.lap(90_000).is_empty());
    assert_eq!(g.ask(Question::Hush), "Je suis là.");
    assert!(!g.lap(90_000).is_empty());
}

#[test]
fn repond_meme_coupe_et_sans_le_jeu() {
    let mut g = practice();
    let off = Config {
        on: false,
        ..Default::default()
    };
    g.coach.configure(off, 1.0, 0);
    assert!(g.lap(90_000).is_empty());
    assert!(g.ask(Question::LastLap).starts_with("une 30"));

    let later = g.now + 60_000;
    g.coach.ask(later, Question::Fuel);
    assert_eq!(g.coach.answer(later).unwrap().text, UNKNOWN);
    assert!(g.coach.answer(later).is_none(), "une seule fois");
}

#[test]
fn montre_les_reponses_sur_les_touches() {
    let mut g = Game::new(SessionKind::Race, opening(None));
    let face = |g: &Game, question| {
        let faces = g.coach.faces(g.now);
        let found = faces.into_iter().find(|f| f.question == question);
        found.map(|f| (format!("{}|{}", f.value, f.note), f.tone))
    };
    let shown = |text: &str, tone| Some((text.to_string(), tone));
    assert!(g.coach.faces(g.now).is_empty(), "avant la première image");

    (g.f.race_laps, g.f.cars, g.f.position) = (12, 20, 4);
    (g.f.air_temp, g.f.fuel) = (24.0, 61.5);
    for (i, t) in g.f.tyres.iter_mut().enumerate() {
        t.core = if i < 2 { 88.0 } else { 92.0 };
    }
    for ms in [90_000, 89_400, 90_000, 90_000] {
        g.lap(ms);
    }
    g.f.pos = 0.0;
    g.now += 20;
    g.coach.frame(g.now, &g.f, g.progress);
    assert_eq!(
        face(&g, Question::LastLap),
        shown("1:30,0|+0,6", Tone::Plain)
    );
    assert_eq!(
        face(&g, Question::BestLap),
        shown("1:29,4|tour 2", Tone::Plain)
    );
    assert_eq!(
        face(&g, Question::Fuel),
        shown("49,5 L|16 tours", Tone::Plain)
    );
    assert_eq!(
        face(&g, Question::Finish),
        shown("Oui|+8 tours", Tone::Plain)
    );
    assert_eq!(face(&g, Question::Left), shown("8|tours", Tone::Plain));
    assert_eq!(face(&g, Question::Place), shown("4|sur 20", Tone::Plain));
    assert_eq!(
        face(&g, Question::Tyres),
        shown("88 / 92|°C av / ar", Tone::Plain)
    );
    assert_eq!(
        face(&g, Question::Track),
        shown("28 °C|air 24 °C", Tone::Plain)
    );
    assert_eq!(face(&g, Question::Stop), shown("Aucun|arrêt", Tone::Plain));
    assert_eq!(
        face(&g, Question::Window),
        shown("|Stratégie ?", Tone::Plain)
    );
    let unknown = [
        Question::Brakes,
        Question::Gaps,
        Question::Summary,
        Question::Repeat,
        Question::Hush,
    ];
    assert_eq!(unknown.map(|q| face(&g, q)), [const { None }; 5]);

    g.f.fuel = 5.0;
    g.now += 20;
    g.coach.frame(g.now, &g.f, g.progress);
    assert_eq!(face(&g, Question::Fuel), shown("5 L|1 tour", Tone::Alert));
    assert_eq!(
        face(&g, Question::Finish),
        shown("Non|manque 21 L", Tone::Alert)
    );

    g.ask(Question::Hush);
    assert_eq!(face(&g, Question::Hush), shown("|Muet", Tone::Alert));
    g.now += 60_000;
    assert_eq!(g.coach.faces(g.now).len(), 1, "le jeu est fermé");
}
