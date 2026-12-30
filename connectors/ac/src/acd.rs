//! Lecture des archives `data.acd`, où la plupart des voitures gardent leurs
//! données. Le pilote l'a acceptée pour les limites de réglage, et pour ce que
//! demandent les pneus : rien d'autre n'est déchiffré, et rien n'est copié ni
//! modifié.

use crate::content::decode;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// Début facultatif d'une archive, suivi d'un numéro de version.
const MARK: i32 = -1111;

/// Bien plus que les limites de n'importe quelle voiture.
const MAX_SIZE: u32 = 1 << 20;

/// Les fichiers d'une archive qui décrivent les limites de réglage.
pub(crate) struct Archive {
    /// Nom en minuscules et texte.
    files: Vec<(String, String)>,
}

impl Archive {
    /// La clé vient du nom du dossier : une voiture renommée est illisible.
    pub fn open(path: &Path, car: &str) -> Option<Self> {
        let file = File::open(path).ok()?;
        // Un petit tampon, car on saute presque tout le fichier.
        Archive::parse(BufReader::with_capacity(512, file), &key(car)?, &is_limit)
    }

    /// Seulement le fichier de ce nom.
    pub fn pick(path: &Path, car: &str, name: &str) -> Option<Self> {
        let file = File::open(path).ok()?;
        let wanted = |n: &str| n.eq_ignore_ascii_case(name);
        Archive::parse(BufReader::with_capacity(512, file), &key(car)?, &wanted)
    }

    fn parse(mut from: impl Read + Seek, key: &str, wanted: &dyn Fn(&str) -> bool) -> Option<Self> {
        let end = from.seek(SeekFrom::End(0)).ok()?;
        from.rewind().ok()?;
        if number(&mut from)? == MARK {
            number(&mut from)?;
        } else {
            from.rewind().ok()?;
        }
        let mut files = Vec::new();
        while from.stream_position().ok()? < end {
            let name = size(&mut from)?;
            let name = String::from_utf8_lossy(&bytes(&mut from, name)?).to_lowercase();
            // Chaque octet du fichier occupe quatre octets dans l'archive.
            let len = size(&mut from)?.checked_mul(4)?;
            if wanted(&name) {
                files.extend(decrypt(&bytes(&mut from, len)?, key).map(|text| (name, text)));
            } else {
                from.seek_relative(len.into()).ok()?;
            }
        }
        Some(Archive { files })
    }

    pub fn read(&self, name: &str) -> Option<&str> {
        let (_, text) = self
            .files
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))?;
        Some(text)
    }
}

fn is_limit(name: &str) -> bool {
    ["setup.ini", "tyres.ini", "aero.ini"].contains(&name) || name.ends_with(".rto")
}

/// `None` si l'auteur du mod a protégé le fichier autrement : on ne cherche pas
/// à passer outre.
fn decrypt(cells: &[u8], key: &str) -> Option<String> {
    let plain: Vec<u8> = cells
        .chunks_exact(4)
        .zip(key.bytes().cycle())
        .map(|(cell, k)| cell[0].wrapping_sub(k))
        .collect();
    let text = plain
        .iter()
        .all(|b| !b.is_ascii_control() || b.is_ascii_whitespace());
    text.then(|| decode(&plain))
}

fn number(from: &mut impl Read) -> Option<i32> {
    let mut b = [0; 4];
    from.read_exact(&mut b).ok()?;
    Some(i32::from_le_bytes(b))
}

fn size(from: &mut impl Read) -> Option<u32> {
    u32::try_from(number(from)?).ok()
}

fn bytes(from: &mut impl Read, len: u32) -> Option<Vec<u8>> {
    if len > MAX_SIZE {
        return None;
    }
    let mut b = vec![0; len as usize];
    from.read_exact(&mut b).ok()?;
    Some(b)
}

/// La clé du jeu : huit nombres tirés du nom du dossier de la voiture.
fn key(car: &str) -> Option<String> {
    let name: Vec<i32> = car.to_lowercase().bytes().map(i32::from).collect();
    let n = name.len();
    // Un nom nul diviserait par zéro ; aucun dossier n'en a.
    if n < 2 || name.contains(&0) {
        return None;
    }
    let upto = |less: usize| n.saturating_sub(less);

    let sum = name.iter().sum::<i32>();
    let pairs = (0..upto(1)).step_by(2).fold(0i32, |a, i| {
        a.wrapping_mul(name[i]).wrapping_sub(name[i + 1])
    });
    let triples = (1..upto(3)).step_by(3).fold(0i32, |a, i| {
        a.wrapping_mul(name[i]) / (name[i + 1] + 27) - 27 - name[i - 1]
    });
    let tail = name[1..].iter().fold(131, |a, c| a - c);
    let fours = (1..upto(4)).step_by(4).fold(66i32, |a, i| {
        a.wrapping_mul(name[i] + 15)
            .wrapping_mul(name[i - 1] + 15)
            .wrapping_add(22)
    });
    let evens = || (0..upto(2)).step_by(2).map(|i| name[i]);
    let minus = evens().fold(101, |a, c| a - c);
    let modulo = evens().fold(171, |a, c| a % c);
    let chain = (0..n - 1).fold(171, |a, i| a / name[i] + name[i + 1]);

    let parts = [sum, pairs, triples, tail, fours, minus, modulo, chain];
    Some(parts.map(|p| (p & 0xff).to_string()).join("-"))
}

#[cfg(test)]
pub(crate) fn pack(car: &str, files: &[(&str, &str)]) -> Vec<u8> {
    let key = key(car).unwrap();
    let mut out = Vec::new();
    for (name, text) in files {
        out.extend(i32::try_from(name.len()).unwrap().to_le_bytes());
        out.extend(name.bytes());
        out.extend(i32::try_from(text.len()).unwrap().to_le_bytes());
        for (b, k) in text.bytes().zip(key.bytes().cycle()) {
            out.extend([b.wrapping_add(k), 0, 0, 0]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive(bytes: Vec<u8>, car: &str) -> Option<Archive> {
        Archive::parse(std::io::Cursor::new(bytes), &key(car).unwrap(), &is_limit)
    }

    fn setup(bytes: Vec<u8>, car: &str) -> Option<String> {
        archive(bytes, car)?.read("setup.ini").map(str::to_string)
    }

    #[test]
    fn retrouve_la_cle_du_jeu() {
        // Valeur obtenue avec une autre implémentation, publiée sur GitHub.
        assert_eq!(
            key("ks_porsche_911_gt3_r_2016").as_deref(),
            Some("145-191-144-93-26-0-15-55")
        );
        assert_eq!(
            key("KS_Porsche_911_GT3_R_2016"),
            key("ks_porsche_911_gt3_r_2016")
        );
        assert!(key("a").is_none());
    }

    #[test]
    fn ne_lit_que_les_limites_de_reglage() {
        let files = [
            ("engine.ini", "[HEADER]\n"),
            ("SETUP.INI", "[FUEL]\r\nMAX=90\r\n"),
            ("final.rto", "3.9|3.9\n"),
        ];
        let plain = pack("test_car", &files);
        let a = archive(plain.clone(), "test_car").unwrap();
        assert_eq!(a.read("setup.ini"), Some("[FUEL]\r\nMAX=90\r\n"));
        assert_eq!(a.read("final.rto"), Some("3.9|3.9\n"));
        assert!(a.read("engine.ini").is_none());
        assert!(a.read("aero.ini").is_none());

        let only = |n: &str| n == "engine.ini";
        let one = Archive::parse(
            std::io::Cursor::new(plain.clone()),
            &key("test_car").unwrap(),
            &only,
        )
        .unwrap();
        assert!(one.read("engine.ini").is_some() && one.read("setup.ini").is_none());

        let mut marked = MARK.to_le_bytes().to_vec();
        marked.extend([0; 4]);
        marked.extend(plain);
        assert!(setup(marked, "test_car").is_some());
    }

    #[test]
    fn une_archive_abimee_ou_protegee_reste_fermee() {
        let text = "[FUEL]\r\nMAX=90\r\n[ARB_FRONT]\r\n";
        let whole = pack("test_car", &[("setup.ini", text)]);
        assert_eq!(setup(whole.clone(), "test_car").as_deref(), Some(text));
        assert!(setup(whole.clone(), "autre_voiture").is_none());
        for end in 0..whole.len() {
            assert!(setup(whole[..end].to_vec(), "test_car").is_none());
        }
        let huge = [i32::MAX.to_le_bytes(), [0; 4]].concat();
        assert!(setup(huge, "test_car").is_none());
    }
}
