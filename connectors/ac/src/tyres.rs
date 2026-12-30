//! Ce que demande la gomme montée : pression et températures idéales.

use crate::acd::Archive;
use crate::content::CarData;
use crate::ini::Ini;
use crate::Install;
use stintlab_core::setup::{IdealPressure, TyreTarget};

/// Part de l'adhérence maximale qui suffit pour être « à bonne température ».
const NEARLY_ALL: f32 = 0.99;

impl Install {
    /// `None` si la voiture est illisible ou si sa gomme n'est pas reconnue.
    pub fn tyre_target(&self, car: &str, mounted: &str) -> Option<TyreTarget> {
        let data = self.car_data(car)?;
        // Une archive ne livre que les limites : une courbe se demande à part.
        let read = |name: &str| match &data {
            CarData::Archive(_) if name.to_lowercase().ends_with(".lut") => {
                let picked = Archive::pick(&self.car_archive(car)?, car, name)?;
                picked.read(name).map(str::to_string)
            }
            _ => data.read(name),
        };
        tyre_target(&read, mounted)
    }
}

/// Ce que demande la gomme, avec les fichiers de la voiture lus par `read`.
pub fn tyre_target(read: &dyn Fn(&str) -> Option<String>, mounted: &str) -> Option<TyreTarget> {
    let ini = Ini::parse(&read("tyres.ini")?);
    let suffix = compound(&ini, mounted)?;
    let ideal = |end| ini.number(&format!("{end}{suffix}"), "PRESSURE_IDEAL");
    let range = |end| {
        let name = ini.get(&format!("THERMAL_{end}{suffix}"), "PERFORMANCE_CURVE")?;
        window(&read(name)?)
    };
    let pressure = ideal("FRONT").zip(ideal("REAR"));
    Some(TyreTarget {
        pressure: pressure.map(|(front, rear)| IdealPressure {
            front: front as f32,
            rear: rear as f32,
        }),
        temps: range("FRONT").zip(range("REAR")).map(|(f, r)| [f, r]),
    })
}

/// La fin des noms de section de la gomme montée. Le jeu l'annonce avec son
/// nom court : « Slick Medium (M) ». Dans le doute, `None`.
fn compound(ini: &Ini, mounted: &str) -> Option<String> {
    let mounted = mounted.trim();
    if mounted.is_empty() {
        return None;
    }
    let mut found = (0..)
        .map(|i| match i {
            0 => String::new(),
            _ => format!("_{i}"),
        })
        .map_while(|suffix| {
            let section = format!("FRONT{suffix}");
            let name = ini.get(&section, "NAME")?.trim().to_string();
            let short = ini.get(&section, "SHORT_NAME").unwrap_or_default().trim();
            let full = format!("{name} ({short})");
            Some((name == mounted || full == mounted, suffix))
        })
        .filter(|(same, _)| *same);
    let (_, suffix) = found.next()?;
    found.next().is_none().then_some(suffix)
}

/// La plage où la courbe « température|adhérence » est presque à son maximum.
fn window(curve: &str) -> Option<(f32, f32)> {
    let point = |line: &str| {
        let (t, grip) = line.split(';').next()?.split_once('|')?;
        Some((t.trim().parse().ok()?, grip.trim().parse().ok()?))
    };
    let points: Vec<(f32, f32)> = curve.lines().filter_map(point).collect();
    if points.len() < 2 || points.windows(2).any(|w| w[1].0 <= w[0].0) {
        return None;
    }
    let best = (0..points.len()).max_by(|a, b| points[*a].1.total_cmp(&points[*b].1))?;
    let enough = NEARLY_ALL * points[best].1;
    let cross =
        |(t0, g0): (f32, f32), (t1, g1): (f32, f32)| t0 + (t1 - t0) * (enough - g0) / (g1 - g0);
    let low = (1..=best).rev().find(|i| points[i - 1].1 < enough);
    let high = (best..points.len() - 1).find(|i| points[i + 1].1 < enough);
    Some((
        low.map_or(f32::NEG_INFINITY, |i| cross(points[i - 1], points[i])),
        high.map_or(f32::INFINITY, |i| cross(points[i], points[i + 1])),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(name: &str) -> Option<String> {
        Some(match name {
            "tyres.ini" => "[FRONT]\nNAME=Slick\nSHORT_NAME=S\nPRESSURE_IDEAL=27\n[REAR]\nPRESSURE_IDEAL=26\n\
                [THERMAL_FRONT]\nPERFORMANCE_CURVE=a.lut\n[THERMAL_REAR]\nPERFORMANCE_CURVE=b.lut\n\
                [FRONT_1]\nNAME=Slick\nSHORT_NAME=M\nPRESSURE_IDEAL=28\n[REAR_1]\nPRESSURE_IDEAL=27\n"
                .into(),
            "a.lut" => "0|0.80\n80|1.00\n100|1.00 ; idéal\n110|0.90\n".into(),
            "b.lut" => "0|0.9\n90|1\n".into(),
            _ => return None,
        })
    }

    #[test]
    fn lit_ce_que_demande_la_gomme_montee() {
        let soft = tyre_target(&read, "Slick (S)").unwrap();
        assert_eq!(soft.pressure.map(|p| (p.front, p.rear)), Some((27.0, 26.0)));
        let [front, rear] = soft.temps.unwrap();
        assert!(
            (front.0 - 76.0).abs() < 0.1 && (front.1 - 101.0).abs() < 0.1,
            "{front:?}"
        );
        assert!(
            (rear.0 - 81.0).abs() < 0.1 && rear.1 == f32::INFINITY,
            "{rear:?}"
        );
        let medium = tyre_target(&read, "Slick (M)").unwrap();
        assert_eq!((medium.pressure.unwrap().front, medium.temps), (28.0, None));
        assert!(
            tyre_target(&read, "Slick").is_none(),
            "deux gommes de ce nom"
        );
        assert!(tyre_target(&read, "Pluie").is_none());
        assert!(tyre_target(&read, "").is_none());
    }
}
