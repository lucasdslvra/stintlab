//! Setups d'Assetto Corsa : limites de la voiture et fichiers du joueur.
//!
//! Dans un setup enregistré, chaque réglage est un entier. Son sens dépend de
//! `SHOW_CLICKS` dans le `setup.ini` de la voiture : 0, la valeur elle-même
//! (en dixièmes de degré pour le carrossage) ; 1, la valeur divisée par le pas ;
//! 2, le nombre de crans depuis le minimum.

use crate::content::{child, read_text, Install};
use crate::ini::{self, Ini};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use stintlab_core::setup::{
    Axle, IdealPressure, Kind, Locked, LockedSetting, Range, Scale, Setting, Setup, Side,
};

/// Dossier des setups valables sur tous les circuits.
pub const GENERIC: &str = "generic";
/// Fichier que le jeu réécrit tout seul avec les derniers réglages utilisés.
pub const LAST: &str = "last";

const CAMBER_STEP: f64 = 0.1;

/// Ce que la voiture permet de régler.
#[derive(Debug, Clone, Default)]
pub struct CarSpec {
    adjusters: Vec<Adjuster>,
    compounds: Vec<Compound>,
    /// Réglages nommés par la voiture, mais sans limites lisibles.
    unlimited: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
struct Adjuster {
    id: String,
    label: Option<String>,
    /// Seulement pour les ailerons, dont le nom ne dit pas la place.
    axle: Option<Axle>,
    range: Range,
    scale: Option<Scale>,
    clicks: bool,
    choices: Vec<String>,
}

#[derive(Debug, Clone)]
struct Compound {
    name: String,
    front: Option<f64>,
    rear: Option<f64>,
}

impl Install {
    /// `None` si la voiture ne laisse pas lire ses limites.
    pub fn car_spec(&self, car: &str) -> Option<CarSpec> {
        let data = self.car_data(car)?;
        CarSpec::read(&|name| data.read(name))
    }
}

impl CarSpec {
    /// Lit les fichiers de la voiture par leur nom, avec `read`.
    pub fn read(read: &dyn Fn(&str) -> Option<String>) -> Option<Self> {
        let ini = Ini::parse(&read("setup.ini")?);
        let mut adjusters: Vec<Adjuster> = ini
            .sections()
            .filter_map(|id| adjuster(&ini, id, read))
            .collect();
        let unlimited = ini
            .sections()
            .filter(|id| !adjusters.iter().any(|a| a.id == *id))
            .filter_map(|id| Some((id.to_string(), ini.get(id, "NAME")?.to_string())))
            .collect();
        // `aero.ini` dit souvent mieux où se trouve chaque aileron.
        let aero = read("aero.ini").map(|t| Ini::parse(&t));
        for a in adjusters.iter_mut().filter(|a| a.id.starts_with("WING_")) {
            a.axle = wing_axle(a.label.as_deref())
                .or_else(|| wing_axle(aero.as_ref()?.get(&a.id, "NAME")));
        }
        let compounds = read("tyres.ini").map(|t| compounds(&Ini::parse(&t)));
        (!adjusters.is_empty()).then(|| CarSpec {
            adjusters,
            compounds: compounds.unwrap_or_default(),
            unlimited,
        })
    }
}

fn adjuster(ini: &Ini, id: &str, read: &dyn Fn(&str) -> Option<String>) -> Option<Adjuster> {
    let label = ini.get(id, "NAME").map(str::to_string);
    if let Some(file) = ini.get(id, "RATIOS") {
        let choices: Vec<String> = read(file)?.lines().filter_map(ratio).collect();
        let max = i32::try_from(choices.len()).ok()? - 1;
        return (max >= 0).then_some(Adjuster {
            id: id.into(),
            label,
            axle: None,
            range: Range {
                min: 0,
                max,
                step: 1,
            },
            scale: None,
            clicks: true,
            choices,
        });
    }
    let (min, max) = (ini.number(id, "MIN")?, ini.number(id, "MAX")?);
    let camber = classify(id).0 == Kind::Camber;
    let step = if camber {
        CAMBER_STEP
    } else {
        ini.number(id, "STEP").filter(|s| *s > 0.0).unwrap_or(1.0)
    };
    let mode = ini.number(id, "SHOW_CLICKS").unwrap_or(0.0) as i32;
    let (range, scale) = match mode {
        0 => {
            let factor = if camber { CAMBER_STEP } else { 1.0 };
            let range = Range {
                min: round(min / factor),
                max: round(max / factor),
                step: round(step / factor).max(1),
            };
            let scale = Scale {
                offset: 0.0,
                factor,
            };
            (range, camber.then_some(scale))
        }
        1 => {
            let range = Range {
                min: round(min / step),
                max: round(max / step),
                step: 1,
            };
            let scale = Scale {
                offset: 0.0,
                factor: step,
            };
            (range, Some(scale))
        }
        2 => {
            let range = Range {
                min: 0,
                max: round((max - min) / step),
                step: 1,
            };
            let scale = Scale {
                offset: min,
                factor: step,
            };
            (range, Some(scale))
        }
        _ => return None,
    };
    (range.min <= range.max).then(|| Adjuster {
        id: id.into(),
        label,
        axle: None,
        range,
        scale,
        clicks: mode != 0,
        choices: Vec::new(),
    })
}

fn round(v: f64) -> i32 {
    v.round() as i32
}

/// Une ligne de fichier `.rto` : « nom|valeur ».
fn ratio(line: &str) -> Option<String> {
    let (_, value) = line.split_once('|')?;
    let value: f64 = value.trim().parse().ok()?;
    Some(format!("{value:.3}"))
}

fn compounds(ini: &Ini) -> Vec<Compound> {
    (0..)
        .map(|i| match i {
            0 => String::new(),
            _ => format!("_{i}"),
        })
        .map_while(|suffix| {
            let (front, rear) = (format!("FRONT{suffix}"), format!("REAR{suffix}"));
            Some(Compound {
                name: ini.get(&front, "NAME")?.to_string(),
                front: ini.number(&front, "PRESSURE_IDEAL"),
                rear: ini.number(&rear, "PRESSURE_IDEAL"),
            })
        })
        .collect()
}

/// Type et place d'un réglage d'après son nom dans les fichiers.
fn classify(id: &str) -> (Kind, Option<Axle>, Option<Side>) {
    use {Axle::*, Kind::*, Side::*};
    let whole = match id {
        "TYRES" => Some((Compound, None)),
        "FUEL" => Some((Fuel, None)),
        "FRONT_BIAS" => Some((BrakeBias, None)),
        "BRAKE_POWER_MULT" => Some((BrakePower, None)),
        "ENGINE_LIMITER" => Some((EngineLimiter, None)),
        "ABS" => Some((Abs, None)),
        "TRACTION_CONTROL" => Some((TractionControl, None)),
        "FINAL_GEAR_RATIO" | "FINAL_RATIO" => Some((FinalGear, None)),
        "ARB_FRONT" => Some((AntiRoll, Some(Front))),
        "ARB_REAR" => Some((AntiRoll, Some(Rear))),
        "DIFF_POWER" => Some((DiffPower, None)),
        "DIFF_COAST" => Some((DiffCoast, None)),
        "DIFF_PRELOAD" => Some((DiffPreload, None)),
        "FRONT_DIFF_POWER" => Some((DiffPower, Some(Front))),
        "FRONT_DIFF_COAST" => Some((DiffCoast, Some(Front))),
        "FRONT_DIFF_PRELOAD" => Some((DiffPreload, Some(Front))),
        "REAR_DIFF_POWER" => Some((DiffPower, Some(Rear))),
        "REAR_DIFF_COAST" => Some((DiffCoast, Some(Rear))),
        "REAR_DIFF_PRELOAD" => Some((DiffPreload, Some(Rear))),
        _ => None,
    };
    if let Some((kind, axle)) = whole {
        return (kind, axle, None);
    }
    let Some((name, place)) = id.rsplit_once('_') else {
        return (Other, None, None);
    };
    if name == "WING" {
        return (Wing, None, None);
    }
    if name == "GEAR" || name == "INTERNAL_GEAR" {
        return (Gear, None, None);
    }
    let (axle, side) = match place {
        "LF" => (Front, Left),
        "RF" => (Front, Right),
        "LR" => (Rear, Left),
        "RR" => (Rear, Right),
        _ => return (Other, None, None),
    };
    let kind = match name {
        "PRESSURE" => Pressure,
        "CAMBER" => Camber,
        "TOE_OUT" => Toe,
        "SPRING_RATE" => Spring,
        "ROD_LENGTH" => RideHeight,
        "PACKER_RANGE" => Packer,
        "BUMP_STOP_RATE" => BumpStop,
        "DAMP_BUMP" => SlowBump,
        "DAMP_FAST_BUMP" => FastBump,
        "DAMP_REBOUND" => SlowRebound,
        "DAMP_FAST_REBOUND" => FastRebound,
        _ => Other,
    };
    (kind, Some(axle), Some(side))
}

/// Dans un setup enregistré, la première est le rapport 2 : 0 est la marche
/// arrière et 1 le point mort.
fn saved_id(id: &str) -> String {
    if id == "FINAL_GEAR_RATIO" {
        return "FINAL_RATIO".into();
    }
    match id.strip_prefix("GEAR_").and_then(|n| n.parse::<u32>().ok()) {
        Some(n) => format!("INTERNAL_GEAR_{}", n + 1),
        None => id.into(),
    }
}

/// « Rear wing » ou « Front splitter » : le nom dit où est l'aileron.
fn wing_axle(label: Option<&str>) -> Option<Axle> {
    let label = label?.to_lowercase();
    if label.contains("front") || label.contains("splitter") {
        Some(Axle::Front)
    } else if label.contains("rear") {
        Some(Axle::Rear)
    } else {
        None
    }
}

/// Lit le texte d'un setup. Sans `spec`, les limites restent inconnues.
pub fn read_setup(text: &str, spec: Option<&CarSpec>) -> Setup {
    let ini = Ini::parse(text);
    let value = |id: &str| ini.number(id, "VALUE").map(round);
    let mut settings = Vec::new();
    let compounds = spec.map_or(&[][..], |s| &s.compounds);
    let compound = value("TYRES").unwrap_or(0);
    if compounds.len() > 1 {
        settings.push(Setting {
            id: "TYRES".into(),
            kind: Kind::Compound,
            axle: None,
            side: None,
            label: None,
            value: compound,
            range: Some(Range {
                min: 0,
                max: compounds.len() as i32 - 1,
                step: 1,
            }),
            scale: None,
            clicks: true,
            choices: compounds.iter().map(|c| c.name.clone()).collect(),
        });
    }
    match spec {
        Some(spec) => settings.extend(spec.adjusters.iter().filter_map(|a| {
            let id = saved_id(&a.id);
            let (kind, axle, side) = classify(&a.id);
            Some(Setting {
                value: value(&id)?,
                id,
                kind,
                axle: axle.or(a.axle),
                side,
                label: a.label.clone(),
                range: Some(a.range),
                scale: a.scale,
                clicks: a.clicks,
                choices: a.choices.clone(),
            })
        })),
        None => settings.extend(ini.sections().filter(|id| *id != "TYRES").filter_map(|id| {
            let (kind, axle, side) = classify(id);
            // Un rapport est un numéro dans une liste qu'on n'a pas.
            if matches!(kind, Kind::Other | Kind::Gear | Kind::FinalGear) {
                return None;
            }
            let scale = Scale {
                offset: 0.0,
                factor: CAMBER_STEP,
            };
            Some(Setting {
                value: value(id)?,
                id: id.into(),
                kind,
                axle,
                side,
                label: None,
                range: None,
                scale: (kind == Kind::Camber).then_some(scale),
                clicks: false,
                choices: Vec::new(),
            })
        })),
    }
    let ideal = usize::try_from(compound)
        .ok()
        .and_then(|i| compounds.get(i))
        .and_then(|c| {
            Some(IdealPressure {
                front: c.front? as f32,
                rear: c.rear? as f32,
            })
        });
    Setup {
        locked: spec.map_or_else(Vec::new, |s| locked(s, &settings)),
        settings,
        limits_known: spec.is_some(),
        ideal_pressure: ideal,
    }
}

/// Ce que la voiture cite sans qu'on puisse le changer dans ce setup.
fn locked(spec: &CarSpec, settings: &[Setting]) -> Vec<LockedSetting> {
    let locked = |id: &str, axle: Option<Axle>, label: Option<String>, why| {
        let (kind, known, _) = classify(id);
        LockedSetting {
            id: saved_id(id),
            kind,
            axle: known.or(axle),
            label,
            why,
        }
    };
    let only = spec.compounds.first().filter(|_| spec.compounds.len() == 1);
    let only = only.map(|c| locked("TYRES", None, Some(c.name.clone()), Locked::OneChoice));
    let unlimited = spec
        .unlimited
        .iter()
        .map(|(id, name)| locked(id, None, Some(name.clone()), Locked::NoLimits));
    let absent = spec
        .adjusters
        .iter()
        .filter(|a| !settings.iter().any(|s| s.id == saved_id(&a.id)))
        .map(|a| locked(&a.id, a.axle, a.label.clone(), Locked::NotInSetup));
    only.into_iter().chain(unlimited).chain(absent).collect()
}

/// Le même setup avec d'autres valeurs.
pub fn change_setup(text: &str, changes: &[(String, i32)]) -> String {
    changes.iter().fold(text.to_string(), |text, (id, value)| {
        ini::replace(&text, id, "VALUE", &value.to_string())
    })
}

/// Dossier de la voiture pour laquelle le setup a été fait, s'il le dit.
pub fn setup_car(text: &str) -> Option<String> {
    Ini::parse(text).get("CAR", "MODEL").map(str::to_string)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupFile {
    /// Dossier du circuit, ou `generic`.
    pub track: String,
    pub name: String,
    /// Secondes depuis 1970, UTC.
    pub modified: i64,
    pub path: PathBuf,
}

/// Le dossier `Documents/Assetto Corsa/setups`.
#[derive(Debug, Clone)]
pub struct SetupDir {
    root: PathBuf,
}

impl SetupDir {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        SetupDir { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Setups d'une voiture, le plus récent d'abord.
    pub fn list(&self, car: &str) -> Vec<SetupFile> {
        let entries = |dir: &Path| fs::read_dir(dir).into_iter().flatten().flatten();
        let Some(dir) = child(&self.root, car) else {
            return Vec::new();
        };
        let mut out: Vec<SetupFile> = entries(&dir)
            .filter(|t| t.path().is_dir())
            .flat_map(|t| {
                let track = t.file_name().to_string_lossy().into_owned();
                entries(&t.path())
                    .filter_map(|f| {
                        let path = f.path();
                        let ini = path.extension()?.eq_ignore_ascii_case("ini");
                        let modified = f.metadata().ok()?.modified().ok()?;
                        ini.then(|| SetupFile {
                            track: track.clone(),
                            name: path
                                .file_stem()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into(),
                            modified: modified
                                .duration_since(UNIX_EPOCH)
                                .map_or(0, |d| d.as_secs() as i64),
                            path,
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        out.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.name.cmp(&b.name)));
        out
    }

    fn file(&self, car: &str, track: &str, name: &str) -> Option<PathBuf> {
        child(
            &child(&child(&self.root, car)?, track)?,
            &format!("{name}.ini"),
        )
    }

    pub fn read(&self, car: &str, track: &str, name: &str) -> Option<String> {
        read_text(&self.file(car, track, name)?)
    }

    pub fn path(&self, car: &str, track: &str, name: &str) -> Option<PathBuf> {
        self.file(car, track, name).filter(|p| p.is_file())
    }

    /// Crée un fichier. Refuse d'en remplacer un.
    pub fn create(&self, car: &str, track: &str, name: &str, text: &str) -> io::Result<()> {
        let path = self
            .file(car, track, name)
            .filter(|_| valid_name(name))
            .ok_or(io::ErrorKind::InvalidFilename)?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    }
}

/// Un nom que Windows et le jeu acceptent tous les deux.
pub fn valid_name(name: &str) -> bool {
    const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];
    let lower = name.to_lowercase();
    let device = |p: &str| {
        lower
            .strip_prefix(p)
            .is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit()))
    };
    !name.is_empty()
        && name.chars().count() <= 60
        && name.trim() == name
        && !name.ends_with('.')
        && !name
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
        && lower != LAST
        && !RESERVED.contains(&lower.as_str())
        && !device("com")
        && !device("lpt")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAR: &str = "[DISPLAY_METHOD]\nSHOW_CLICKS=1\n[GEARS]\nUSE_GEARSET=0\n\
        [GEAR_1]\nRATIOS=first.rto\nNAME=First\n\
        [PRESSURE_LF]\nSHOW_CLICKS=0\nMIN=15\nMAX=40\nSTEP=1\n\
        [CAMBER_LF]\nSHOW_CLICKS=0\nMIN=-3.8\nMAX=0.8\nSTEP=1\n\
        [TOE_OUT_LF]\nSHOW_CLICKS=2\nMIN=-60\nMAX=60\nSTEP=10\n\
        [ARB_FRONT]\nSHOW_CLICKS=2\nMIN=25500\nMAX=43500\nSTEP=4500\n\
        [SPRING_RATE_LF]\nSHOW_CLICKS=0\nMIN=37\nMAX=58\nSTEP=7\n\
        [DAMP_BUMP_LF]\nSHOW_CLICKS=1\nMIN=500\nMAX=2000\nSTEP=100\n\
        [WING_1]\nNAME=Wing A\nMIN=0\nMAX=5\nSTEP=1\n[WING_2]\nNAME=Rear wing\nMIN=0\nMAX=12\nSTEP=1\n[CASSE]\nMIN=3\nMAX=1\n";
    const TYRES: &str = "[FRONT]\nNAME=Slick S\nPRESSURE_IDEAL=27\n[REAR]\nPRESSURE_IDEAL=26\n\
        [FRONT_1]\nNAME=Slick M\nPRESSURE_IDEAL=28 ; psi\n[REAR_1]\nPRESSURE_IDEAL=27.5\n";
    const SAVED: &str =
        "[CAR]\r\nMODEL=test\r\n[TYRES]\r\nVALUE=1\r\n[INTERNAL_GEAR_2]\r\nVALUE=1\r\n\
        [PRESSURE_LF]\r\nVALUE=23\r\n[CAMBER_LF]\r\nVALUE=-27\r\n[TOE_OUT_LF]\r\nVALUE=5\r\n\
        [ARB_FRONT]\r\nVALUE=2\r\n[SPRING_RATE_LF]\r\nVALUE=44\r\n[DAMP_BUMP_LF]\r\nVALUE=12\r\n\
        [WING_1]\r\nVALUE=2\r\n[WING_2]\r\nVALUE=4\r\n";

    fn install(root: &Path) -> Install {
        let data = root.join("content/cars/test/data");
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(root.join("content/tracks")).unwrap();
        fs::write(data.join("setup.ini"), CAR).unwrap();
        fs::write(data.join("tyres.ini"), TYRES).unwrap();
        fs::write(data.join("aero.ini"), "[WING_1]\nNAME=FRONT\n").unwrap();
        fs::write(data.join("first.rto"), "13//35|2.692\n14//33|2.357\n\n").unwrap();
        Install::at(root).unwrap()
    }

    #[test]
    fn lit_les_limites_dans_l_unite_du_fichier() {
        let dir = tempfile::tempdir().unwrap();
        let game = install(dir.path());
        assert!(game.car_spec("absente").is_none());
        let spec = game.car_spec("test").unwrap();
        let setup = read_setup(SAVED, Some(&spec));
        assert!(setup.limits_known);
        assert_eq!(setup.ideal_pressure.map(|p| p.rear), Some(27.5));

        let get = |id: &str| setup.settings.iter().find(|s| s.id == id).unwrap();
        let range = |id: &str| get(id).range.map(|r| (r.min, r.max, r.step)).unwrap();
        assert_eq!(range("PRESSURE_LF"), (15, 40, 1));
        assert_eq!(range("CAMBER_LF"), (-38, 8, 1));
        assert_eq!(range("TOE_OUT_LF"), (0, 12, 1));
        assert_eq!(range("ARB_FRONT"), (0, 4, 1));
        assert_eq!(range("SPRING_RATE_LF"), (37, 58, 7));
        assert_eq!(range("DAMP_BUMP_LF"), (5, 20, 1));

        let real = |id: &str| {
            let s = get(id);
            let scale = s.scale.unwrap();
            scale.offset + f64::from(s.value) * scale.factor
        };
        assert!((real("CAMBER_LF") + 2.7).abs() < 1e-9);
        assert_eq!(real("TOE_OUT_LF"), -10.0);
        assert_eq!(real("ARB_FRONT"), 34_500.0);
        assert_eq!(real("DAMP_BUMP_LF"), 1_200.0);

        assert_eq!(get("INTERNAL_GEAR_2").choices, ["2.692", "2.357"]);
        assert_eq!(get("TYRES").choices, ["Slick S", "Slick M"]);
        assert_eq!(get("WING_1").axle, Some(Axle::Front));
        assert_eq!(get("WING_2").axle, Some(Axle::Rear));
        assert_eq!(get("SPRING_RATE_LF").moved(-1), Some(37));
        assert_eq!(get("SPRING_RATE_LF").moved(-2), None);
        assert!(!setup.settings.iter().any(|s| s.id == "CASSE"));
        assert_eq!(setup.locked, []);
    }

    #[test]
    fn dit_ce_qui_ne_se_regle_pas() {
        let read = |name: &str| {
            Some(match name {
                "setup.ini" => "[DISPLAY_METHOD]\nSHOW_CLICKS=0\n[ARB_FRONT]\nMIN=0\nMAX=4\n\
                    [WING_2]\nNAME=Rear wing\nMIN=0\nMAX=9\n[KERS]\nNAME=Récupération\n\
                    [CUSTOM_7]\nNAME=Volet mobile\nMIN=1\nMAX=6\n"
                    .to_string(),
                "tyres.ini" => "[FRONT]\nNAME=XR-7\n".to_string(),
                _ => return None,
            })
        };
        let spec = CarSpec::read(&read).unwrap();
        let text = "[ARB_FRONT]\nVALUE=2\n[CUSTOM_7]\nVALUE=3\n";
        let setup = read_setup(text, Some(&spec));
        // Un réglage que l'app ne connaît pas garde son nom et ses limites.
        let own = setup.settings.iter().find(|s| s.id == "CUSTOM_7").unwrap();
        assert_eq!((own.kind, own.value), (Kind::Other, 3));
        assert_eq!(own.label.as_deref(), Some("Volet mobile"));
        assert_eq!(own.range.map(|r| (r.min, r.max)), Some((1, 6)));

        let why: Vec<_> = setup
            .locked
            .iter()
            .map(|l| (l.id.as_str(), l.axle, l.why))
            .collect();
        assert_eq!(
            why,
            [
                ("TYRES", None, Locked::OneChoice),
                ("KERS", None, Locked::NoLimits),
                ("WING_2", Some(Axle::Rear), Locked::NotInSetup),
            ]
        );
        assert_eq!(read_setup(text, None).locked, []);
    }

    #[test]
    fn sans_les_fichiers_de_la_voiture_les_limites_sont_inconnues() {
        let setup = read_setup(SAVED, None);
        assert!(!setup.limits_known);
        let ids: Vec<&str> = setup.settings.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids.len(), 8, "{ids:?}");
        assert!(setup.settings.iter().all(|s| s.range.is_none()));
    }

    #[test]
    fn cree_un_setup_sans_jamais_en_remplacer_un() {
        let dir = tempfile::tempdir().unwrap();
        let setups = SetupDir::new(dir.path());
        let text = change_setup(SAVED, &[("ARB_FRONT".into(), 1)]);
        assert_eq!(
            text,
            SAVED.replace("[ARB_FRONT]\r\nVALUE=2", "[ARB_FRONT]\r\nVALUE=1")
        );
        setups.create("test", "mugello", "stint-01", &text).unwrap();
        let again = setups.create("test", "mugello", "stint-01", "autre");
        assert_eq!(again.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(setups.read("test", "mugello", "stint-01").unwrap(), text);
        let list = setups.list("test");
        assert_eq!(
            (list[0].track.as_str(), list[0].name.as_str()),
            ("mugello", "stint-01")
        );
        assert_eq!(setup_car(&text).as_deref(), Some("test"));
        for (track, name) in [
            ("mugello", "../x"),
            ("..", "x"),
            ("mugello", "last"),
            ("a/b", "x"),
        ] {
            assert!(
                setups.create("test", track, name, "").is_err(),
                "{track} {name}"
            );
        }
        assert!(["CON", "com1", "a.", " a", "", "a:b"]
            .iter()
            .all(|n| !valid_name(n)));
        assert!(valid_name("Qualif été (2)"));
    }
}
