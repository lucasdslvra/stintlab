//! Toutes les phrases, écrites d'avance. Les numéros sont ceux du document de
//! conception. `{}` reçoit les valeurs, dans l'ordre.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Session,
    Lap,
    Fuel,
    Weather,
    Tyres,
    Race,
    Spotter,
    Flags,
    Trial,
    Driving,
    Balance,
    Stand,
    Cheer,
    App,
}

/// Combien l'assistant parle, du moins au plus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Essential,
    Normal,
    Full,
}

#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub id: &'static str,
    pub family: Family,
    /// À partir de quel niveau elle est dite.
    pub level: Level,
    /// La plus petite passe d'abord.
    pub rank: u8,
    /// Au-delà, elle n'intéresse plus personne. En ms.
    pub life_ms: u32,
    pub texts: [&'static str; 3],
    /// De quoi remplir la phrase quand on veut seulement l'écouter.
    pub sample: &'static [&'static str],
}

const SHORT: u32 = 20_000;
/// Les ordres qui doivent attendre la prochaine ligne droite.
const KEPT: u32 = 90_000;

macro_rules! lines {
    ($($id:ident $family:ident $level:ident $rank:literal $life:expr, [$a:literal, $b:literal, $c:literal], [$($s:literal),*];)*) => {
        pub const LINES: &[Line] = &[$(Line {
            id: stringify!($id),
            family: Family::$family,
            level: Level::$level,
            rank: $rank,
            life_ms: $life,
            texts: [$a, $b, $c],
            sample: &[$($s),*],
        },)*];
    };
}

lines! {
    D1 Session Normal 5 KEPT, ["Salut. {} à {}, piste à {} degrés.", "{}, {}. La piste est à {} degrés.", "C'est parti. {} à {}, {} degrés en piste."], ["BMW M3 GT2", "Mugello", "28"];
    D2 Session Normal 6 KEPT, ["Je n'ai pas encore de repère ici. Fais un premier tour propre.", "Première fois ici pour moi. Il me faut un tour propre.", "Aucun chrono ici pour l'instant. Commence par un tour propre."], [];
    D3 Session Normal 6 KEPT, ["Ton meilleur ici : {}.", "Ton record ici est de {}.", "À battre : {}."], ["une 47, 9"];
    D5 Session Normal 7 KEPT, ["Setup {}.", "Tu roules avec le setup {}.", "Setup déclaré : {}."], ["Mugello course 3"];
    D7 Session Normal 6 KEPT, ["Tour de sortie. Mets les pneus en température.", "Chauffe tes pneus sur ce tour.", "Prends ce tour pour chauffer les pneus."], [];
    D8 Session Normal 6 SHORT, ["Encore {} de chauffe.", "Continue la chauffe, encore {}.", "Les pneus chauffent encore, {}."], ["1 tour"];
    D9 Session Normal 3 SHORT, ["C'est parti, ce tour compte.", "Tour lancé, vas-y.", "À toi, je chronomètre."], [];
    D11 Session Normal 4 SHORT, ["Il reste {} minutes.", "Encore {} minutes.", "Plus que {} minutes."], ["10"];
    D12 Session Essential 2 SHORT, ["C'est ton dernier tour lancé.", "Dernier tour lancé, applique-toi.", "Après ce tour, c'est fini."], [];
    D13 Session Essential 2 SHORT, ["Plus le temps pour un autre tour.", "Le temps va manquer pour un autre tour.", "Pas de tour de plus, le temps est trop court."], [];

    C1 Lap Normal 4 SHORT, ["{}.", "Tour en {}.", "{} sur ce tour."], ["une 48, 3"];
    C2 Lap Normal 4 SHORT, ["{}, meilleur tour.", "Meilleur tour, {}.", "{}, ton meilleur du stint."], ["une 48, 3"];
    C3 Lap Normal 3 SHORT, ["{}, record battu de {}.", "Record ! {}, {} de mieux.", "{}, record. {} de mieux."], ["une 47, 6", "3 dixièmes"];
    C4 Lap Normal 4 SHORT, ["{}, {} de perdus.", "{}, à {} du meilleur.", "{}. Écart, {}."], ["une 48, 9", "6 dixièmes"];
    C5 Lap Normal 5 SHORT, ["Perdu surtout {}.", "Le temps part {}.", "Presque tout est perdu {}."], ["au virage 7"];
    C6 Lap Full 6 SHORT, ["Perdu un peu partout.", "Aucun virage en particulier, c'est réparti.", "La perte est répartie sur le tour."], [];
    C7 Lap Normal 5 15_000, ["Secteur {}, {} d'avance.", "Secteur {}, {} de gagnés.", "Secteur {}, gagné {}."], ["1", "2 dixièmes"];
    C8 Lap Normal 5 15_000, ["Secteur {}, {} de retard.", "Secteur {}, à {}.", "Secteur {}, perdu {}."], ["2", "3 dixièmes"];
    C9 Lap Normal 5 15_000, ["Meilleur secteur {}.", "Secteur {}, le meilleur du stint.", "Ton meilleur secteur {}."], ["2"];
    C10 Lap Full 5 8_000, ["{} d'avance, garde ça propre.", "Tu as {} d'avance.", "{} d'avance, reste calme."], ["4 dixièmes"];
    C11 Lap Normal 3 SHORT, ["Trop de roues dehors, je ne compte pas ce tour.", "Hors piste, ce tour ne compte pas.", "Tour écarté, trop de roues dehors."], [];
    C12 Lap Normal 5 SHORT, ["Tour trop lent, je l'écarte.", "Trop lent, celui-là ne compte pas.", "J'écarte ce tour, trop loin du meilleur."], [];
    C13 Lap Full 6 SHORT, ["Trois tours en {}, très régulier.", "Très régulier, trois tours en {}.", "Trois tours de suite en {}, bien."], ["2 dixièmes"];
    C14 Lap Full 7 SHORT, ["Tes tours varient beaucoup. Vise la régularité.", "{} d'écart entre tes tours, régularise.", "Cherche d'abord la régularité."], ["1 seconde 4"];
    C15 Lap Full 7 SHORT, ["Tu peux faire {} en assemblant.", "Ton tour idéal est en {}.", "Tout assemblé, ça donne {}."], ["une 47, 7"];
    C16 Lap Full 6 SHORT, ["Trois tours de suite plus rapides.", "Tu progresses à chaque tour.", "Ça descend à chaque tour, continue."], [];
    C17 Lap Full 6 SHORT, ["Le rythme baisse, {} par tour.", "Tu perds {} à chaque tour.", "Tes tours ralentissent de {} à chaque fois."], ["3 dixièmes"];
    C18 Lap Normal 3 SHORT, ["{}, enfin sous {}.", "{} ! Tu es sous {}.", "Record, {}. Sous {}."], ["une 47, 9", "la minute 48"];

    E1 Fuel Normal 6 KEPT, ["Tu consommes {} au tour.", "Consommation : {} au tour.", "Tu brûles {} par tour."], ["2,9 litres"];
    E2 Fuel Normal 4 SHORT, ["Essence pour {} tours.", "Il te reste {} tours d'essence.", "Tu as {} tours dans le réservoir."], ["10"];
    E3 Fuel Essential 2 KEPT, ["Essence pour {} tours.", "Plus que {} tours d'essence.", "Attention, essence pour {} tours."], ["3"];
    E4 Fuel Essential 1 KEPT, ["Dernier tour d'essence, rentre.", "Rentre à la fin du tour, plus d'essence.", "Essence pour ce tour seulement, rentre."], [];
    E5 Fuel Normal 4 KEPT, ["Tu as assez d'essence pour finir.", "Essence bonne jusqu'à l'arrivée.", "Côté essence, tu vas au bout."], [];
    E6 Fuel Essential 2 KEPT, ["Il manque {} pour finir.", "Tu es court de {} pour aller au bout.", "Essence : il manque {} pour l'arrivée."], ["2 litres"];
    E7 Fuel Essential 3 KEPT, ["Lève plus tôt, économise {} litre par tour.", "Économise {} litre par tour.", "Il faut gagner {} litre à chaque tour."], ["0,2"];
    E8 Fuel Essential 3 KEPT, ["C'est bon, tu tiens jusqu'au bout.", "L'essence suffit maintenant.", "Bien économisé, tu iras au bout."], [];

    E9 Fuel Essential 1 KEPT, ["Ajoute {} à l'arrêt.", "À l'arrêt, remets {}.", "Il te faut {} de plus à l'arrêt."], ["34 litres"];
    E10 Fuel Normal 4 KEPT, ["Tu consommes plus que prévu, {} litre par tour.", "Consommation au-dessus du plan, {} litre par tour.", "Plus gourmand que le plan, {} litre par tour."], ["0,2"];

    M1 Weather Full 7 KEPT, ["La piste a pris {} degrés.", "Piste plus chaude de {} degrés.", "{} degrés de plus en piste."], ["4"];
    M2 Weather Full 7 KEPT, ["La piste refroidit, {} degrés de moins.", "Piste plus froide de {} degrés.", "{} degrés de moins en piste."], ["4"];
    M3 Weather Full 7 KEPT, ["L'adhérence monte, {} pour cent.", "Plus de grip, {} pour cent.", "La piste s'améliore, {} pour cent."], ["98"];
    M4 Weather Full 7 KEPT, ["Vent à {} kilomètres-heure.", "Il y a du vent, {} kilomètres-heure.", "Attention au vent, {} kilomètres-heure."], ["25"];

    P1 Tyres Normal 4 KEPT, ["Pneus encore froids, vas-y doucement.", "Les pneus sont froids, prends ton temps.", "Pneus froids, attention à l'adhérence."], [];
    P2 Tyres Normal 4 KEPT, ["Pneus à bonne température, tu peux attaquer.", "Les pneus sont prêts, vas-y.", "Température des pneus correcte, c'est bon."], [];
    P3 Tyres Full 5 KEPT, ["Les {} sont prêts, pas encore les {}.", "Pneus {} chauds, il manque les {}.", "Bons à l'{}, encore froids à l'{}."], ["avant", "arrière"];
    P4 Tyres Normal 4 KEPT, ["Pneus avant trop chauds.", "Tes pneus avant surchauffent.", "Trop chaud à l'avant, ménage tes pneus."], [];
    P5 Tyres Normal 4 KEPT, ["Pneus arrière trop chauds.", "Tes pneus arrière surchauffent.", "Trop chaud à l'arrière, ménage tes pneus."], [];
    P7 Tyres Full 5 KEPT, ["Température redescendue, c'est bon.", "Tes pneus sont revenus à bonne température.", "Les pneus ont refroidi, tu peux y aller."], [];
    P8 Tyres Full 6 KEPT, ["Les pneus sont stables.", "Pneus stables d'un tour à l'autre.", "Tes pneus ne bougent plus, c'est stable."], [];
    P9 Tyres Full 6 KEPT, ["Pressions à chaud correctes.", "Tes pressions sont bonnes.", "Pressions dans la bonne plage."], [];
    P10 Tyres Normal 5 KEPT, ["Pression {} {}, de {}.", "Pneu {}, {} de {}.", "Pression {}, {} de {}."], ["arrière gauche", "trop haute", "1,1 psi"];
    P11 Tyres Normal 5 KEPT, ["Pressions {} {}.", "Pneus {}, pressions {}.", "À l'{}, tes pressions sont {}."], ["avant", "trop basses"];
    P12 Tyres Full 6 KEPT, ["Les pressions montent encore, attends pour juger.", "Pressions pas encore stables.", "Tes pressions bougent encore."], [];
    P16 Tyres Full 6 KEPT, ["Les pneus {} baissent plus vite que les {}.", "Tu uses plus les {} que les {}.", "Les pneus {} fatiguent avant les {}."], ["arrière", "avant"];
    P17 Tyres Normal 5 KEPT, ["Les pneus faiblissent, tu perds {} par tour.", "Tes pneus baissent, {} de perdus à chaque tour.", "Pneus fatigués, {} de moins par tour."], ["2 dixièmes"];

    R1 Race Normal 2 KEPT, ["Départ {} sur {}.", "Tu pars {} sur {}.", "Sur la grille, {} sur {}."], ["cinquième", "20"];
    R2 Race Normal 3 KEPT, ["Premier tour bouclé, tu es {}.", "Fin du premier tour, tu es {}.", "Tu passes {} après un tour."], ["cinquième"];
    R3 Race Normal 3 SHORT, ["Tu es {}.", "Te voilà {}.", "Tu passes {}."], ["quatrième"];
    R4 Race Normal 3 SHORT, ["Place perdue, tu es {}.", "Tu recules, {}.", "Tu perds une place, {} maintenant."], ["sixième"];
    R5 Race Normal 3 SHORT, ["Tu es en tête.", "Tu mènes la course.", "Premier, tu es en tête."], [];
    R6 Race Normal 3 KEPT, ["Mi-course, tu es {}.", "La moitié est faite, tu es {}.", "Moitié de course, {}."], ["quatrième"];
    R7 Race Normal 3 KEPT, ["Encore {} tours.", "Il reste {} tours.", "Plus que {} tours."], ["5"];
    R9 Race Essential 1 KEPT, ["Dernier tour.", "C'est le dernier tour.", "Dernier tour, reste propre."], [];
    R10 Race Normal 3 KEPT, ["Il y aura un tour de plus après le temps.", "Un tour de plus à la fin du temps.", "Après le temps, encore un tour."], [];
    R11 Race Essential 1 KEPT, ["Arrêt dans deux tours.", "Tu t'arrêtes dans deux tours.", "Encore deux tours, puis arrêt au stand."], [];
    R12 Race Essential 0 40_000, ["Rentre à la fin de ce tour.", "Arrêt à la fin de ce tour.", "Tu rentres au stand ce tour-ci."], [];
    R13 Race Essential 0 4_000, ["Rentre maintenant.", "Au stand, maintenant.", "Maintenant, rentre."], [];
    R14 Race Essential 0 KEPT, ["Essence et pneus neufs.", "Fais le plein prévu, et pneus neufs.", "Pneus neufs et essence."], [];
    R15 Race Essential 0 KEPT, ["Pas de changement de pneus, seulement l'essence.", "Seulement l'essence, garde tes pneus.", "Garde tes pneus, juste l'essence."], [];
    R16 Race Essential 1 KEPT, ["Fenêtre d'arrêt ouverte.", "Tu peux faire ton arrêt obligatoire.", "La fenêtre d'arrêt est ouverte."], [];
    R17 Race Essential 1 KEPT, ["Plus que deux tours pour ton arrêt obligatoire.", "Arrêt obligatoire, il te reste deux tours.", "Fais ton arrêt obligatoire dans les deux tours."], [];
    R18 Race Normal 2 KEPT, ["Arrêt obligatoire fait.", "Ton arrêt obligatoire est validé.", "C'est bon pour l'arrêt obligatoire."], [];
    R19 Race Essential 1 KEPT, ["Tu as raté l'arrêt prévu. Rentre au prochain tour.", "Arrêt manqué, rentre au prochain passage.", "L'arrêt était prévu là. Rentre au tour suivant."], [];
    R20 Race Normal 2 KEPT, ["Pneus froids, prudence aux premiers virages.", "Tes pneus sont froids, attention.", "Pneus pas encore chauds, reste prudent."], [];
    R22 Race Essential 1 KEPT, ["Arrivée. Tu finis {}.", "C'est fini, tu es {}.", "Ligne franchie, {}."], ["quatrième"];
    R23 Race Normal 4 KEPT, ["Meilleur tour en course, {}.", "Ton meilleur tour, {}.", "Ton tour le plus rapide, {}."], ["une 48, 6"];

    G1 Spotter Essential 0 1_000, ["À gauche.", "À gauche.", "À gauche."], [];
    G2 Spotter Essential 0 1_000, ["À droite.", "À droite.", "À droite."], [];
    G3 Spotter Essential 0 1_000, ["Des deux côtés.", "Des deux côtés.", "Des deux côtés."], [];
    G4 Spotter Essential 0 1_000, ["Deux à {}.", "Deux à {}.", "Deux à {}."], ["gauche"];
    G5 Spotter Essential 0 1_000, ["Toujours à {}.", "Toujours à {}.", "Toujours à {}."], ["droite"];
    G6 Spotter Essential 0 1_000, ["Libre à {}.", "Libre à {}.", "Libre à {}."], ["gauche"];
    G7 Spotter Essential 0 1_000, ["C'est libre.", "C'est libre.", "C'est libre."], [];
    G8 Spotter Essential 0 1_000, ["Voiture arrêtée devant.", "Voiture arrêtée devant.", "Voiture arrêtée devant."], [];
    G9 Spotter Essential 0 1_000, ["Voiture lente devant.", "Voiture lente devant.", "Voiture lente devant."], [];
    G10 Spotter Essential 0 1_000, ["Voiture qui sort des stands.", "Voiture qui sort des stands.", "Voiture qui sort des stands."], [];
    G11 Spotter Normal 2 8_000, ["Il est juste derrière.", "Il est dans tes roues.", "Il te colle, défends-toi."], [];
    G12 Spotter Normal 3 SHORT, ["Il te rattrape, {} par tour.", "Derrière, il revient de {} par tour.", "Celui de derrière reprend {} par tour."], ["3 dixièmes"];
    G13 Spotter Normal 3 SHORT, ["Tu le rattrapes, {} par tour.", "Tu reviens sur lui, {} par tour.", "Tu reprends {} par tour à celui de devant."], ["2 dixièmes"];
    G14 Spotter Normal 4 SHORT, ["Tu le rejoins dans {}.", "À ce rythme, tu es sur lui dans {}.", "Encore {} et tu es sur lui."], ["3 tours"];
    G15 Spotter Normal 4 SHORT, ["Écart devant : {}.", "Devant, il a {} d'avance.", "Celui de devant est à {}."], ["2 secondes"];
    G16 Spotter Normal 4 SHORT, ["Écart derrière : {}.", "Derrière, il est à {}.", "Tu as {} d'avance sur celui de derrière."], ["1 seconde 2"];
    G17 Spotter Normal 4 SHORT, ["Tu creuses l'écart.", "Il décroche derrière.", "Tu t'échappes, continue."], [];
    G18 Spotter Normal 2 8_000, ["Tu es à portée, moins d'une seconde devant.", "Moins d'une seconde, tu peux l'attaquer.", "Il est à moins d'une seconde devant."], [];
    G19 Spotter Normal 2 SHORT, ["Celui de devant rentre aux stands.", "Devant, il rentre aux stands.", "Il rentre, celui de devant."], [];
    G20 Spotter Normal 2 SHORT, ["Celui de derrière rentre aux stands.", "Derrière, il rentre aux stands.", "Il rentre, celui de derrière."], [];
    G21 Spotter Normal 1 4_000, ["Retardataire devant.", "Attention, retardataire.", "Un retardataire devant toi."], [];
    G22 Spotter Normal 1 5_000, ["Le leader arrive, il va te prendre un tour.", "Le leader est derrière, il a un tour d'avance.", "Leader derrière toi, il te prend un tour."], [];
    G23 Spotter Full 5 SHORT, ["Devant, {}. {} {}.", "Il fait {}, {} {}.", "Il est en {}, {} {}."], ["une 48, 1", "2 dixièmes", "plus vite"];
    G24 Spotter Essential 0 1_000, ["Spotter coupé, je ne vois plus les autres voitures.", "Spotter coupé, je ne vois plus les autres voitures.", "Spotter coupé, je ne vois plus les autres voitures."], [];

    A1 Flags Essential 0 6_000, ["Drapeau jaune.", "Jaune, prudence.", "Attention, drapeau jaune."], [];
    A2 Flags Essential 1 6_000, ["Piste libre.", "Fin du drapeau jaune.", "Plus de jaune, vas-y."], [];
    A3 Flags Essential 0 6_000, ["Drapeau bleu, laisse passer.", "Bleu, laisse passer.", "Drapeau bleu."], [];
    A4 Flags Essential 0 SHORT, ["Drapeau noir.", "Drapeau noir pour toi.", "Noir, tu es exclu."], [];
    A5 Flags Essential 1 SHORT, ["Drapeau à damier.", "Damier.", "Damier, c'est fini."], [];
    A6 Flags Essential 1 SHORT, ["Pénalité.", "Tu as une pénalité.", "Pénalité pour toi."], [];
    A7 Flags Essential 1 SHORT, ["Pénalité de {} secondes.", "{} secondes de pénalité.", "Tu prends {} secondes de pénalité."], ["5"];
    A8 Flags Essential 1 SHORT, ["Contact. Dégâts {}.", "Tu as des dégâts {}.", "Voiture abîmée {}."], ["à l'avant"];
    A12 Flags Full 5 SHORT, ["Ça va ? Reprends tranquillement.", "Prends ton temps et repars.", "Repars quand la piste est libre."], [];

    S1 Trial Normal 5 KEPT, ["Nouveau setup. Il me faut trois tours valides.", "Essai du nouveau setup. Trois tours valides et je compare.", "On teste ce setup. Fais trois tours valides."], [];
    S2 Trial Normal 6 SHORT, ["Encore {}.", "Il m'en faut encore, {}.", "Continue, encore {}."], ["2 tours valides"];
    S3 Trial Normal 6 SHORT, ["Il m'en faut toujours {}.", "Toujours {} à faire.", "On reste à {}."], ["2 tours valides"];
    S4 Trial Normal 3 KEPT, ["C'est bon, j'ai assez de tours. Tu peux rentrer.", "J'ai mes tours valides. Rentre quand tu veux.", "Stint terminé, tu peux rentrer."], [];

    R24 Race Essential 1 KEPT, ["Undercut possible, rentre à la fin de ce tour.", "Rentre à la fin de ce tour, l'undercut peut passer.", "Arrête-toi avant lui, l'undercut est possible."], [];
    R25 Race Essential 1 KEPT, ["Overcut possible, rentre à la fin du tour {}.", "Rentre après le tour {}, l'overcut peut passer.", "Arrête-toi à la fin du tour {} pour l'overcut."], ["14"];
    R26 Race Essential 1 KEPT, ["Pas d'overcut, rentre dès que possible.", "Rester te coûte du temps, rentre vite.", "L'overcut ne passe pas, arrête-toi vite."], [];
    R27 Race Normal 2 KEPT, ["Celui de derrière peut tenter l'undercut.", "Attention, undercut possible derrière.", "Derrière, il peut passer en s'arrêtant avant toi."], [];
    R28 Race Essential 1 KEPT, ["Il tente l'undercut derrière, rentre vite.", "Undercut derrière, arrête-toi dès que possible.", "Il peut te passer par les stands, rentre vite."], [];
    R29 Race Normal 1 SHORT, ["Il ressort devant toi.", "Il sort des stands, devant toi.", "Il est ressorti devant."], [];
    R30 Race Normal 1 SHORT, ["Il ressort derrière toi.", "Il sort des stands, derrière toi.", "Il est ressorti derrière."], [];

    S5 Trial Normal 4 KEPT, ["Pour l'instant, le nouveau setup gagne {}.", "Ce setup gagne {} pour le moment.", "Bon début, {} de mieux avec ce setup."], ["2 dixièmes"];
    S6 Trial Normal 5 KEPT, ["Trop tôt pour dire si c'est mieux.", "Je ne vois pas encore de différence nette.", "L'écart est encore trop faible pour juger."], [];
    S7 Trial Normal 5 KEPT, ["{} a disparu {}.", "{} n'est plus là {}.", "{} est réglé {}."], ["Le sous-virage", "au virage 5"];
    S8 Trial Normal 5 KEPT, ["{} est toujours là {}.", "{} n'a pas bougé {}.", "{} reste présent {}."], ["Le sous-virage", "au virage 5"];
    S9 Trial Full 6 KEPT, ["Tu sens la différence ? Tu me diras au stand.", "Retiens ce que tu sens, on en parle au stand.", "Note ce que tu ressens pour le stand."], [];
    S10 Trial Normal 4 KEPT, ["Pour l'instant, ce setup perd {}.", "Ce setup est plus lent de {} pour le moment.", "Avec ce setup, tu perds {} pour l'instant."], ["2 dixièmes"];

    V7 Driving Normal 4 KEPT, ["{}, tu freines {} mètres trop tôt.", "{}, freine {} mètres plus tard.", "{}, tu peux freiner {} mètres plus loin."], ["Virage 7", "8"];
    V8 Driving Normal 4 KEPT, ["{}, tu freines trop tard et tu y perds.", "{}, freine un peu plus tôt, tu iras plus vite.", "{}, ton meilleur passage freinait plus tôt."], ["Virage 7"];
    V9 Driving Full 5 KEPT, ["Ton freinage {} varie de {} mètres.", "Freinage variable {}, {} mètres.", "{}, ton freinage bouge de {} mètres."], ["au virage 7", "12"];
    V10 Driving Normal 4 KEPT, ["{}, il te manque {} kilomètres-heure.", "{}, tu passes {} kilomètres-heure moins vite.", "{}, vise {} kilomètres-heure de plus."], ["Virage 3", "4"];
    V11 Driving Normal 4 KEPT, ["{}, tu peux remettre les gaz plus tôt.", "{}, tu attends trop avant d'accélérer.", "{}, ton meilleur passage accélérait plus tôt."], ["Virage 5"];
    V12 Driving Full 4 SHORT, ["Meilleur passage {}.", "C'est mieux {}, garde ça.", "Bien {}, ton meilleur passage."], ["au virage 7"];
    V14 Driving Full 6 KEPT, ["Tu es au rupteur en bout de ligne droite.", "Rupteur en dernière, la boîte est trop courte.", "Tu butes au rupteur en dernière."], [];
    V15 Driving Normal 4 KEPT, ["Tu sors souvent {}.", "Encore une sortie {}.", "Deuxième sortie {}, prends de la marge."], ["au virage 6"];
    V16 Driving Normal 1 5_000, ["Attention {}, tu es sorti là.", "Prudence {}.", "Garde de la marge {}."], ["au virage 6"];
    V17 Driving Normal 4 KEPT, ["Priorité {}, c'est là que tu perds le plus.", "Concentre-toi {}, c'est ta plus grosse perte.", "Ton temps est à gagner {}."], ["au virage 9"];

    B1 Balance Normal 4 KEPT, ["L'avant glisse {}, à l'entrée.", "Sous-virage {}, à l'entrée.", "L'avant ne mord pas {}, à l'entrée."], ["au virage 5"];
    B2 Balance Normal 4 KEPT, ["L'avant glisse {}, en plein milieu.", "Sous-virage {}, au point de corde.", "L'avant décroche {}, en plein milieu."], ["au virage 5"];
    B3 Balance Normal 4 KEPT, ["L'avant élargit {}, à la sortie.", "Sous-virage {}, à la sortie.", "La voiture élargit {}, à la sortie."], ["au virage 5"];
    B4 Balance Normal 4 KEPT, ["L'arrière décroche {}, au freinage.", "Arrière instable {}, au freinage.", "L'arrière bouge {}, au freinage."], ["au virage 1"];
    B5 Balance Normal 4 KEPT, ["L'arrière glisse {}, à la sortie.", "Survirage {}, à la sortie.", "L'arrière décroche {}, à la sortie."], ["au virage 9"];
    B6 Balance Normal 5 KEPT, ["Ça vient de la voiture, on verra au stand.", "C'est le setup, on règle ça au stand.", "Ce n'est pas toi, on en parle au stand."], [];
    B7 Balance Normal 5 KEPT, ["Ce n'est pas à chaque tour, c'est plutôt ton pilotage.", "Ça dépend des tours, regarde ton pilotage.", "Pas à tous les tours, joue sur ton pilotage."], [];
    B9 Balance Normal 5 KEPT, ["Suspension {} en butée {}.", "La suspension {} arrive au bout {}.", "La suspension {} tape {}."], ["avant", "au virage 3"];

    T0 Stand Normal 5 KEPT, ["{}, meilleur en {}.", "Bilan, {}. Le meilleur en {}.", "Tu as {}, meilleur en {}."], ["2 tours valides", "une 48, 3"];
    T1 Stand Normal 5 KEPT, ["{}, meilleur en {}, moyenne en {}.", "Bilan, {}. Meilleur en {}, moyenne {}.", "Tu as {}. Le meilleur en {}, la moyenne en {}."], ["5 tours valides", "une 48, 3", "une 48, 9"];
    T2 Stand Normal 5 KEPT, ["Aucun tour valide, je ne peux rien analyser.", "Pas de tour valide cette fois.", "Rien d'exploitable, il me faut un tour valide."], [];
    T3 Stand Normal 5 KEPT, ["Il me faut trois tours valides pour te conseiller.", "Pas assez de tours pour un conseil, il m'en faut trois.", "Refais-moi trois tours valides et je te conseille."], [];
    T4 Stand Normal 5 KEPT, ["Tu perds surtout {}, {} par tour.", "Le plus gros est {}, {} par tour.", "Ta plus grosse perte est {}, {} à chaque tour."], ["au virage 7", "3 dixièmes"];
    T5 Stand Normal 5 KEPT, ["Je ne toucherais pas au setup, c'est du pilotage.", "Garde ce setup, le temps est dans ton pilotage.", "Les écarts viennent du pilotage, pas de la voiture."], [];
    T6 Stand Normal 5 KEPT, ["C'est la voiture, {} glisse presque à chaque tour.", "Ça vient du setup, {} glisse trop souvent.", "Le problème est dans la voiture, {} glisse régulièrement."], ["l'avant"];
    T7 Stand Normal 5 KEPT, ["Il y a un peu des deux, la voiture et ton pilotage.", "Une partie vient du setup, une autre de toi.", "Setup et pilotage, chacun sa part."], [];
    T8 Stand Normal 5 KEPT, ["Rien à changer, la voiture est équilibrée.", "La voiture est bien, ne touche à rien.", "Je ne vois aucun défaut, garde ce setup."], [];
    T9 Stand Normal 5 KEPT, ["Je ne peux pas juger l'équilibre avec ces tours.", "Mes mesures ne suffisent pas pour juger l'équilibre.", "Sur l'équilibre, je ne me prononce pas."], [];
    T10 Stand Full 5 KEPT, ["En assemblant tout, tu peux faire {}.", "Ton tour idéal est en {}.", "Avec tes meilleurs secteurs, ça donne {}."], ["une 47, 7"];
    T11 Stand Normal 5 KEPT, ["Qu'est-ce que tu as senti {} ? Réponds sur l'écran.", "Dis-moi sur l'écran ce que tu as senti {}.", "J'ai besoin de ton ressenti {}, note-le sur l'écran."], ["au virage 5"];
    T12 Stand Normal 5 KEPT, ["{}, {}.", "{}. Mon conseil, {}.", "{}. Essaie ça, {}."], ["L'avant glisse en entrée", "assouplis la barre avant"];
    T26 Stand Normal 5 KEPT, ["Ton dernier rapport est trop court, tu touches le rupteur.", "Allonge le dernier rapport, tu es au rupteur.", "Dernière trop courte, le moteur bute au rupteur."], [];
    T27 Stand Normal 5 KEPT, ["Ton dernier rapport est trop long pour ce circuit.", "Raccourcis le dernier rapport, le moteur ne monte pas assez.", "Dernière trop longue, tu n'atteins jamais le régime maxi."], [];
    T28 Stand Normal 5 KEPT, ["J'ai des mesures nettes là-dessus.", "Je suis sûr de mes mesures.", "Les mesures sont claires."], [];
    T29 Stand Normal 5 KEPT, ["C'est probable, à essayer.", "Ça vaut un essai.", "Je pense que ça aidera, essaie."], [];
    T30 Stand Normal 5 KEPT, ["C'est une piste, sans garantie.", "Je n'en suis pas sûr, à toi de voir.", "Simple piste, les mesures sont légères."], [];
    T31 Stand Normal 5 KEPT, ["Mes conseils ont déjà été essayés ici, sans succès.", "Tu as déjà essayé tout ce que je propose.", "Je n'ai rien de nouveau à te proposer."], [];
    T32 Stand Full 5 KEPT, ["Un seul changement à la fois.", "Ne change que ça, pour voir l'effet.", "Change seulement ça avant de repartir."], [];
    T33 Stand Normal 5 KEPT, ["Setup enregistré. Charge {} dans le jeu.", "C'est enregistré, charge {} dans le jeu.", "{} est prêt, charge-le dans le jeu."], ["Mugello course 4"];
    T34 Stand Normal 5 KEPT, ["Je ne connais pas les limites de cette voiture, règle ça dans le jeu.", "Fais le changement dans le jeu, je n'ai pas les limites.", "Limites inconnues, c'est à régler dans le jeu."], [];

    T35 Stand Normal 4 KEPT, ["Le nouveau setup gagne {}. Tu le gardes ?", "C'est mieux, {} de gagnés avec ce setup.", "Ce setup est plus rapide de {}."], ["3 dixièmes"];
    T36 Stand Normal 4 KEPT, ["Le nouveau setup est plus lent de {}. Reviens à l'ancien.", "Tu perds {} avec ce setup, reprends l'ancien.", "{} de perdus. Je reviendrais à l'ancien setup."], ["2 dixièmes"];
    T37 Stand Normal 4 KEPT, ["L'écart est trop faible pour conclure.", "Pas de différence nette entre les deux setups.", "Je ne peux pas départager les deux setups."], [];
    T38 Stand Normal 4 KEPT, ["Refais trois tours avec l'ancien setup pour confirmer.", "Pour être sûr, reprends l'ancien pendant trois tours.", "Repasse sur l'ancien setup trois tours, pour vérifier."], [];
    T39 Stand Normal 4 KEPT, ["Gain confirmé, c'est bien le setup.", "Confirmé, le nouveau setup est plus rapide.", "L'essai le confirme, garde le nouveau setup."], [];
    T40 Stand Normal 4 KEPT, ["Gain non confirmé, c'était peut-être la piste.", "Je ne peux pas confirmer, l'écart vient peut-être de la piste.", "Essai non concluant, la piste a pu jouer."], [];
    T41 Stand Normal 4 KEPT, ["Setup gardé.", "On garde ce setup.", "D'accord, on continue avec celui-là."], [];
    T42 Stand Normal 4 KEPT, ["Retour à l'ancien setup.", "On revient à l'ancien setup.", "D'accord, on reprend l'ancien setup."], [];
    T43 Stand Normal 4 KEPT, ["Confirmé, l'ancien setup est plus rapide.", "L'ancien setup est meilleur, garde-le.", "Pas de doute, reste sur l'ancien setup."], [];
    T44 Stand Normal 4 KEPT, ["Piste ou essence trop différentes pour comparer les deux setups.", "Les conditions ont trop changé, je ne compare pas les setups.", "Impossible de comparer, la piste ou l'essence ont trop changé."], [];

    H1 Cheer Full 8 SHORT, ["Joli tour.", "Beau tour.", "Bien joué."], [];
    H3 Cheer Full 8 SHORT, ["Pas grave, on repart.", "Ça arrive, reprends ton rythme.", "On oublie, tour suivant."], [];
    H4 Cheer Full 7 SHORT, ["Respire. {} sorties en cinq tours.", "{} sorties en cinq tours, prends de la marge.", "Calme un peu, {} sorties en cinq tours."], ["3"];
    H5 Cheer Full 8 KEPT, ["{} tours d'affilée. Fais une pause quand tu veux.", "Déjà {} tours. Pense à souffler.", "{} tours sans t'arrêter, bien."], ["20"];

    X1 App Essential 0 KEPT, ["Assistant prêt.", "Je suis là.", "La voix marche."], [];
    X2 App Essential 0 KEPT, ["Je ne reçois plus le jeu.", "Plus de données du jeu.", "J'ai perdu le jeu."], [];
    X3 App Essential 1 SHORT, ["C'est revenu.", "Je reçois le jeu de nouveau.", "Le jeu est revenu."], [];
    X4 App Essential 1 SHORT, ["Enregistrement en pause.", "Je mets l'enregistrement en pause.", "Pause, je n'enregistre plus."], [];
    X5 App Essential 1 KEPT, ["Je n'ai pas pu enregistrer ce tour.", "Ce tour n'est pas enregistré.", "Problème, le tour n'est pas enregistré."], [];
}

impl Line {
    /// Faux si la phrase dépend d'un signal du jeu jamais vérifié en piste :
    /// elle reste muette tant que le pilote ne demande pas à l'essayer.
    pub fn proven(&self) -> bool {
        let unseen = ["R1", "R16", "R17", "R18"].contains(&self.id);
        !unseen && (self.family != Family::Flags || self.id == "A12")
    }

    pub fn find(id: &str) -> Option<&'static Line> {
        LINES.iter().find(|l| l.id == id)
    }

    /// La formulation `variant`, avec ses valeurs.
    pub fn fill(&self, variant: usize, values: &[impl AsRef<str>]) -> String {
        let mut parts = self.texts[variant % 3].split("{}");
        let mut out = parts.next().unwrap_or_default().to_string();
        for (i, part) in parts.enumerate() {
            out += values.get(i).map_or("", |v| v.as_ref());
            out += part;
        }
        out
    }

    pub fn example(&self) -> String {
        self.fill(0, self.sample)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn chaque_phrase_est_unique_et_complete() {
        let ids: HashSet<_> = LINES.iter().map(|l| l.id).collect();
        assert_eq!(ids.len(), LINES.len());
        for l in LINES {
            let texts: HashSet<_> = l.texts.iter().collect();
            // Un appel du spotter se reconnaît au premier mot : toujours le même.
            let wanted = if l.family == Family::Spotter && l.rank == 0 {
                1
            } else {
                3
            };
            assert_eq!(texts.len(), wanted, "{}", l.id);
            for t in l.texts {
                assert!(t.matches("{}").count() <= l.sample.len(), "{} : {t}", l.id);
            }
        }
    }

    /// Une phrase trop longue ne trouverait jamais sa ligne droite.
    #[test]
    fn les_phrases_dites_en_roulant_sont_courtes() {
        let parked = ["D1", "D2", "D5", "S1", "H5"];
        let long: Vec<_> = LINES
            .iter()
            .filter(|l| !parked.contains(&l.id) && l.family != Family::Stand)
            .flat_map(|l| (0..3).map(|i| l.fill(i, l.sample)))
            .filter(|text| crate::duration_ms(text) > 4_000)
            .collect();
        assert!(long.is_empty(), "{long:#?}");
    }
}
