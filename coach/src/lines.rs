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
    Trial,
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

    M1 Weather Full 7 KEPT, ["La piste a pris {} degrés.", "Piste plus chaude de {} degrés.", "{} degrés de plus en piste."], ["4"];
    M2 Weather Full 7 KEPT, ["La piste refroidit, {} degrés de moins.", "Piste plus froide de {} degrés.", "{} degrés de moins en piste."], ["4"];
    M3 Weather Full 7 KEPT, ["L'adhérence monte, {} pour cent.", "Plus de grip, {} pour cent.", "La piste s'améliore, {} pour cent."], ["98"];
    M4 Weather Full 7 KEPT, ["Vent à {} kilomètres-heure.", "Il y a du vent, {} kilomètres-heure.", "Attention au vent, {} kilomètres-heure."], ["25"];

    S1 Trial Normal 5 KEPT, ["Nouveau setup. Il me faut trois tours valides.", "Essai du nouveau setup. Trois tours valides et je compare.", "On teste ce setup. Fais trois tours valides."], [];
    S2 Trial Normal 6 SHORT, ["Encore {}.", "Il m'en faut encore, {}.", "Continue, encore {}."], ["2 tours valides"];
    S3 Trial Normal 6 SHORT, ["Il m'en faut toujours {}.", "Toujours {} à faire.", "On reste à {}."], ["2 tours valides"];
    S4 Trial Normal 3 KEPT, ["C'est bon, j'ai assez de tours. Tu peux rentrer.", "J'ai mes tours valides. Rentre quand tu veux.", "Stint terminé, tu peux rentrer."], [];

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
            assert_eq!(texts.len(), 3, "{}", l.id);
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
            .filter(|l| !parked.contains(&l.id))
            .flat_map(|l| (0..3).map(|i| l.fill(i, l.sample)))
            .filter(|text| crate::duration_ms(text) > 4_000)
            .collect();
        assert!(long.is_empty(), "{long:#?}");
    }
}
