//! Setups du joueur : lequel est utilisé, en créer, en comparer.

use crate::engine::{AnalysisJob, Engine, StintAction};
use crate::{demo, engine::text};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;
use stintlab_coach::{alike, Change, Trial as Verdict};
use stintlab_connector_ac::{
    change_setup, read_setup, setup_car, valid_name, CarSpec, SetupDir, GENERIC,
};
use stintlab_core::Setup;
use stintlab_engine::{Comparison, Move};
use stintlab_storage::{Place, StintRow, StoredSetup};
use tempfile::TempDir;

/// Un stint plus court dépend trop d'un seul tour.
const MIN_LAPS: u32 = 3;
/// Au-delà, le pilote a pu changer autant que la voiture, en secondes.
const SAME_DAY: i64 = 12 * 3_600;

/// De quoi juger le setup en cours d'essai.
pub enum TrialJob {
    Compare(Box<CompareJob>),
    /// Temps moyens avec l'ancien setup, le nouveau, puis l'ancien encore.
    Back([i32; 3]),
}

impl TrialJob {
    pub fn run(self) -> Option<Verdict> {
        match self {
            TrialJob::Compare(job) => job.run().ok()?.comparison.as_ref().map(Verdict::new),
            TrialJob::Back([old, new, again]) => Some(Verdict::back(old, new, again)),
        }
    }
}

/// Les réglages d'un setup. L'essence baisse en roulant et n'en est pas un.
fn values(text: &str) -> Option<BTreeMap<String, i32>> {
    let settings = read_setup(text, None).settings.into_iter();
    let values: BTreeMap<_, _> = settings
        .filter(|s| s.id != "FUEL")
        .map(|s| (s.id, s.value))
        .collect();
    (!values.is_empty()).then_some(values)
}

/// Un setup ne pèse que quelques kilo-octets.
const MAX_SETUP_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupRef {
    /// Dossier du circuit, ou `generic`.
    pub track: String,
    pub name: String,
}

impl From<&StoredSetup> for SetupRef {
    fn from(s: &StoredSetup) -> Self {
        SetupRef {
            track: s.track.clone(),
            name: s.name.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SetupRow {
    pub track: String,
    pub name: String,
    pub modified: i64,
}

/// Tout ce que montrent les écrans Régler et Setups.
#[derive(Debug, Clone, Serialize)]
pub struct Garage {
    pub car_name: String,
    pub track_name: String,
    /// Dossier où sont créés les nouveaux setups.
    pub track: String,
    pub files: Vec<SetupRow>,
    pub active: Option<SetupRef>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComparedStint {
    pub stint_id: i64,
    /// Fichier utilisé. Il a pu changer depuis, `setup` non.
    pub file: Option<SetupRef>,
    pub setup: Option<Setup>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StintComparison {
    pub before: ComparedStint,
    pub after: ComparedStint,
    /// `None` si l'un des deux n'a plus de tour valide lisible.
    pub comparison: Option<Comparison>,
}

/// Un stint et les réglages de la voiture à ce moment-là.
#[derive(Debug, Clone, Serialize)]
pub struct Trial {
    #[serde(flatten)]
    pub stint: StintRow,
    /// Vide si le setup est inconnu.
    pub values: BTreeMap<String, i32>,
}

pub struct CompareJob {
    ids: (i64, i64),
    before: AnalysisJob,
    after: AnalysisJob,
}

impl CompareJob {
    pub fn run(self) -> Result<StintComparison, String> {
        let side = |id, job: &AnalysisJob| ComparedStint {
            stint_id: id,
            file: job.setup.as_ref().map(SetupRef::from),
            setup: job
                .setup
                .as_ref()
                .map(|s| read_setup(&s.text, job.spec.as_ref())),
        };
        let (before, after) = (
            side(self.ids.0, &self.before),
            side(self.ids.1, &self.after),
        );
        let sections = self.after.sections.clone();
        let (first, second) = (self.before.laps()?, self.after.laps()?);
        Ok(StintComparison {
            before,
            after,
            comparison: stintlab_engine::compare(
                first.iter().map(|(l, s)| (l.as_ref(), *s)),
                second.iter().map(|(l, s)| (l.as_ref(), *s)),
                &sections,
            ),
        })
    }
}

/// Les setups de la démonstration vivent dans un dossier temporaire, effacé
/// avec elle.
pub struct DemoGarage {
    pub dir: SetupDir,
    pub active: Option<SetupRef>,
    _files: TempDir,
}

impl DemoGarage {
    pub fn new() -> io::Result<Self> {
        let files = TempDir::with_prefix("stintlab-demo-")?;
        let dir = SetupDir::new(files.path());
        dir.create(demo::CAR, demo::TRACK_NAME, "stint-01", &demo::base_setup())?;
        Ok(DemoGarage {
            dir,
            active: Some(SetupRef {
                track: demo::TRACK_NAME.into(),
                name: "stint-01".into(),
            }),
            _files: files,
        })
    }
}

fn active_key(place: &Place) -> String {
    format!("setup:{}:{}", place.car, place.track)
}

impl Engine {
    /// Le setup qui vient d'être chargé est-il nouveau ici ?
    pub(crate) fn change(&self, setup: &str) -> Change {
        let new = values(setup);
        let known = self.stints().unwrap_or_default();
        let same = |s: &StintRow| s.setup_text.as_deref().and_then(values) == new;
        match known.first() {
            // Seule l'essence a changé.
            Some(last) if new.is_some() && same(last) => Change::Same,
            Some(_) if new.is_some() && known.iter().any(same) => Change::Back,
            _ => Change::New,
        }
    }

    /// Le stint en cours, face au dernier roulé avec un autre setup. S'il
    /// reprend l'ancien, c'est un essai A/B/A. `None` s'il n'y a rien à juger.
    pub(crate) fn trial_job(&self) -> Option<TrialJob> {
        let current = match self.demo {
            true => 0,
            false => self.current.as_ref()?.stint_id?,
        };
        let stints = self.stints().ok()?;
        let (last, older) = stints.split_first()?;
        if last.id != current || last.valid_laps < MIN_LAPS {
            return None;
        }
        let of = |s: &StintRow| s.setup_text.as_deref().and_then(values);
        let now = of(last)?;
        let recent = |s: &&StintRow| last.started_at - s.started_at < SAME_DAY;
        let older: Vec<&StintRow> = older.iter().filter(recent).collect();
        let other = |s: &StintRow| s.valid_laps >= MIN_LAPS && of(s).is_some_and(|v| v != now);
        let near = older
            .iter()
            .position(|s| other(s) && alike(&s.weather, &last.weather));
        let i = near.or_else(|| older.iter().position(|s| other(s)))?;
        let new = older[i];
        let before: Vec<_> = older[i + 1..]
            .iter()
            .filter(|s| of(s).as_ref() == Some(&now))
            .collect();
        if before.is_empty() {
            let job = self.compare_job(new.id, last.id).ok()?;
            return Some(TrialJob::Compare(Box::new(job)));
        }
        near?;
        let old = before
            .into_iter()
            .find(|s| s.valid_laps >= MIN_LAPS && alike(&s.weather, &new.weather))?;
        Some(TrialJob::Back([old.mean_ms, new.mean_ms, last.mean_ms]))
    }

    /// La voiture et le circuit en cours, ou ceux de la dernière session.
    pub fn place(&self) -> Result<Place, String> {
        if let Some(c) = &self.current {
            return Ok(Place {
                car: c.info.car.clone(),
                car_name: c.view.car_name.clone(),
                track: c.info.track.clone(),
                layout: c.info.layout.clone(),
                track_name: c.view.track_name.clone(),
            });
        }
        let last = self.storage.last_place().map_err(text)?;
        last.filter(|_| !self.demo).ok_or_else(|| {
            "Roule d'abord quelques mètres : StintLab saura quelle voiture régler.".into()
        })
    }

    fn setup_dir(&self) -> &SetupDir {
        self.demo_garage.as_ref().map_or(&self.setups, |d| &d.dir)
    }

    pub fn car_spec(&self, car: &str) -> Option<CarSpec> {
        if self.demo {
            return CarSpec::read(&demo::car_file);
        }
        self.install.as_ref()?.car_spec(car)
    }

    /// Le setup du stint en cours.
    fn running_setup(&self) -> Option<SetupRef> {
        Some(self.current.as_ref()?.setup.as_ref()?.into())
    }

    /// Le setup que le pilote a choisi, sinon le dernier que le jeu a écrit
    /// pour ce circuit.
    fn active(&self, place: &Place) -> Option<SetupRef> {
        if let Some(demo) = &self.demo_garage {
            return demo.active.clone();
        }
        let chosen: Option<SetupRef> = self
            .storage
            .setting(&active_key(place))
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok());
        let exists = |s: &SetupRef| self.setups.path(&place.car, &s.track, &s.name).is_some();
        chosen
            .filter(exists)
            .or_else(|| self.running_setup().filter(exists))
            .or_else(|| {
                let files = self.setups.list(&place.car);
                let of = |track: &str| {
                    files
                        .iter()
                        .find(|f| f.track.eq_ignore_ascii_case(track))
                        .map(|f| SetupRef {
                            track: f.track.clone(),
                            name: f.name.clone(),
                        })
                };
                of(&place.track).or_else(|| of(GENERIC))
            })
    }

    /// Le setup actif avec son contenu du moment.
    pub(crate) fn active_setup(&self) -> Option<StoredSetup> {
        let place = self.place().ok()?;
        let SetupRef { track, name } = self.active(&place)?;
        Some(StoredSetup {
            text: self.setup_dir().read(&place.car, &track, &name)?,
            track,
            name,
        })
    }

    pub fn garage(&self) -> Result<Garage, String> {
        let place = self.place()?;
        Ok(Garage {
            files: self
                .setup_dir()
                .list(&place.car)
                .into_iter()
                .map(|f| SetupRow {
                    track: f.track,
                    name: f.name,
                    modified: f.modified,
                })
                .collect(),
            active: self.active(&place),
            car_name: place.car_name,
            track_name: place.track_name,
            track: place.track,
        })
    }

    fn setup_text(&self, place: &Place, setup: &SetupRef) -> Result<String, String> {
        self.setup_dir()
            .read(&place.car, &setup.track, &setup.name)
            .ok_or_else(|| format!("Le setup « {} » est introuvable.", setup.name))
    }

    pub fn setup(&self, setup: &SetupRef) -> Result<Setup, String> {
        let place = self.place()?;
        let content = self.setup_text(&place, setup)?;
        Ok(read_setup(&content, self.car_spec(&place.car).as_ref()))
    }

    /// Déclare le setup chargé dans le jeu. Les tours déjà faits avec un autre
    /// ne se mélangent pas : un nouveau stint commence.
    pub fn use_setup(&mut self, setup: SetupRef) -> Result<(), String> {
        let place = self.place()?;
        let loaded = self.setup(&setup)?;
        let running = self.running_setup().as_ref() == Some(&setup);
        if let Some(demo) = &mut self.demo_garage {
            demo.active = Some(setup);
        } else {
            let value = serde_json::to_string(&setup).map_err(text)?;
            self.storage
                .set_setting(&active_key(&place), &value)
                .map_err(text)?;
        }
        if running {
            return Ok(());
        }
        self.stint(StintAction::New);
        self.source.setup_changed(&loaded);
        Ok(())
    }

    /// Crée un setup à partir d'un autre, dans le dossier du circuit.
    pub fn create_setup(
        &self,
        base: &SetupRef,
        name: &str,
        changes: &[(String, i32)],
    ) -> Result<SetupRef, String> {
        let place = self.place()?;
        let content = self.setup_text(&place, base)?;
        let known = read_setup(&content, self.car_spec(&place.car).as_ref());
        for (id, value) in changes {
            let setting = known.settings.iter().find(|s| s.id == *id);
            // Sans limites connues, rien ne dit que le jeu accepterait la valeur.
            if !setting.is_some_and(|s| s.range.is_some() && s.accepts(*value)) {
                return Err(format!("La valeur {value} est refusée pour {id}."));
            }
        }
        self.add_setup(&place, name, &change_setup(&content, changes))
    }

    fn add_setup(&self, place: &Place, name: &str, content: &str) -> Result<SetupRef, String> {
        if !valid_name(name) {
            return Err("Ce nom n'est pas utilisable. Évite les caractères \\ / : * ? \" < > | et le nom « last », réservé au jeu.".into());
        }
        self.setup_dir()
            .create(&place.car, &place.track, name, content)
            .map_err(|e| match e.kind() {
                io::ErrorKind::AlreadyExists => format!("Le setup « {name} » existe déjà."),
                _ => format!("Le setup n'a pas pu être créé : {e}"),
            })?;
        Ok(SetupRef {
            track: place.track.clone(),
            name: name.into(),
        })
    }

    /// Copie un fichier `.ini` dans les setups de la voiture, sous un nom libre.
    pub fn import_setup(&self, file: &Path) -> Result<SetupRef, String> {
        let place = self.place()?;
        let size = fs::metadata(file).map_err(text)?.len();
        if size > MAX_SETUP_BYTES {
            return Err("Ce fichier est trop gros pour être un setup.".into());
        }
        let bytes = fs::read(file).map_err(text)?;
        let content = String::from_utf8_lossy(&bytes);
        if let Some(car) = setup_car(&content) {
            if !car.eq_ignore_ascii_case(&place.car) {
                return Err(format!(
                    "Ce setup est fait pour « {car} », pas pour la {}.",
                    place.car_name
                ));
            }
        }
        let setup = read_setup(&content, self.car_spec(&place.car).as_ref());
        if setup.settings.is_empty() {
            return Err("Ce fichier ne contient aucun réglage de cette voiture.".into());
        }
        let outside: Vec<&str> = setup
            .settings
            .iter()
            .filter(|s| !s.accepts(s.value))
            .map(|s| s.id.as_str())
            .collect();
        if !outside.is_empty() {
            return Err(format!(
                "Des réglages sortent des limites de la voiture : {}.",
                outside.join(", ")
            ));
        }
        let stem = file.file_stem().unwrap_or_default().to_string_lossy();
        // « last » est réécrit par le jeu : on ne peut pas garder ce nom.
        let stem = if valid_name(stem.trim()) {
            stem.trim()
        } else {
            "importé"
        };
        let dir = self.setup_dir();
        let name = (1..)
            .map(|n| match n {
                1 => stem.to_string(),
                _ => format!("{stem} ({n})"),
            })
            .find(|name| dir.path(&place.car, &place.track, name).is_none())
            .unwrap_or_default();
        self.add_setup(&place, &name, &content)
    }

    /// `to` vient de la fenêtre d'enregistrement de Windows, qui a déjà
    /// demandé confirmation si le fichier existe.
    pub fn export_setup(&self, setup: &SetupRef, to: &Path) -> Result<(), String> {
        let place = self.place()?;
        fs::write(to, self.setup_text(&place, setup)?).map_err(text)
    }

    /// Envoie le fichier dans la corbeille.
    pub fn delete_setup(&self, setup: &SetupRef) -> Result<(), String> {
        let place = self.place()?;
        let path = self
            .setup_dir()
            .path(&place.car, &setup.track, &setup.name)
            .ok_or("Ce setup n'existe plus.")?;
        if self.demo {
            return fs::remove_file(path).map_err(text);
        }
        trash::delete(path).map_err(|e| format!("Le setup n'a pas pu être supprimé : {e}"))
    }

    /// Stints comparables à celui en cours, le plus récent d'abord.
    pub fn stints(&self) -> Result<Vec<StintRow>, String> {
        if self.demo {
            return Ok(self.demo_stints());
        }
        self.storage.stints(&self.place()?).map_err(text)
    }

    /// Les mêmes stints, avec les valeurs du setup de chacun.
    pub fn trials(&self) -> Result<Vec<Trial>, String> {
        let values = |text: &str| {
            let setup = read_setup(text, None);
            setup
                .settings
                .into_iter()
                .map(|s| (s.id, s.value))
                .collect()
        };
        let stints = self.stints()?.into_iter();
        Ok(stints
            .map(|stint| Trial {
                values: stint.setup_text.as_deref().map(values).unwrap_or_default(),
                stint,
            })
            .collect())
    }

    pub fn compare_job(&self, before: i64, after: i64) -> Result<CompareJob, String> {
        let job = |id| {
            self.analysis_job(Some(id))?
                .ok_or_else(|| "Ce stint n'existe plus.".to_string())
        };
        Ok(CompareJob {
            ids: (before, after),
            before: job(before)?,
            after: job(after)?,
        })
    }

    /// Changements déjà essayés sans succès ici.
    pub(crate) fn tried(&self, car: &str, track: &str, layout: &str) -> Vec<Move> {
        if self.demo {
            return self.demo_tried.clone();
        }
        let stored = self.storage.tried(car, track, layout).unwrap_or_default();
        stored
            .iter()
            .filter_map(|m| serde_json::from_str(m).ok())
            .collect()
    }

    pub fn set_tried(&mut self, moves: &[Move], on: bool) -> Result<(), String> {
        let place = self.place()?;
        for step in moves {
            if self.demo {
                self.demo_tried.retain(|m| m != step);
                if on {
                    self.demo_tried.push(*step);
                }
                continue;
            }
            let value = serde_json::to_string(step).map_err(text)?;
            if on {
                self.storage.add_tried(&place, &value)
            } else {
                self.storage.remove_tried(&place, &value)
            }
            .map_err(text)?;
        }
        Ok(())
    }
}
