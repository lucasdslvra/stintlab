use crate::grid::Grid;
use crate::CornerReport;
use serde::Serialize;
use stintlab_core::Lap;

/// Gain à partir duquel un virage mérite d'être cité, en ms.
const NOTICEABLE: f32 = 20.0;

/// Les meilleurs secteurs du stint mis bout à bout.
#[derive(Debug, Clone, Serialize)]
pub struct Ideal {
    pub time_ms: i32,
    /// Écart avec le meilleur tour réel, en ms.
    pub gain_ms: i32,
    pub sectors: Vec<IdealSector>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IdealSector {
    pub time_ms: i32,
    /// Tour où ce secteur a été réussi.
    pub lap: u32,
    pub gain_ms: i32,
    /// Virages où ce tour a repris du temps au meilleur, le plus gros gain d'abord.
    pub corners: Vec<u32>,
}

/// Rend `None` si aucun tour n'a de secteurs, ou s'il n'y a qu'un tour.
pub fn ideal(kept: &[(&Lap, Grid)], corners: &[CornerReport]) -> Option<Ideal> {
    let best = (0..kept.len()).min_by_key(|i| kept[*i].0.time_ms)?;
    let (best_lap, best_grid) = &kept[best];
    let count = best_lap.sectors.len();
    let whole: Vec<usize> = (0..kept.len())
        .filter(|i| kept[*i].0.sectors.len() == count)
        .collect();
    if count < 2 || whole.len() < 2 {
        return None;
    }

    let mut start_ms = 0.0;
    let mut sectors = Vec::new();
    for k in 0..count {
        // À temps égal, on garde le meilleur tour.
        let from = *whole
            .iter()
            .min_by_key(|i| (kept[**i].0.sectors[k], **i != best))?;
        let (lap, _) = &kept[from];
        let end_ms = start_ms + best_lap.sectors[k] as f32;
        let mut found: Vec<(f32, u32)> = corners
            .iter()
            .filter(|c| (start_ms..end_ms).contains(&best_grid.clock(c.corner.apex)))
            .map(|c| {
                (
                    c.passes[best].time_ms - c.passes[from].time_ms,
                    c.corner.number,
                )
            })
            .filter(|(gain, _)| *gain >= NOTICEABLE)
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        sectors.push(IdealSector {
            time_ms: lap.sectors[k],
            lap: lap.number,
            gain_ms: best_lap.sectors[k] - lap.sectors[k],
            corners: found.into_iter().map(|(_, number)| number).collect(),
        });
        start_ms = end_ms;
    }
    let time_ms = sectors.iter().map(|s| s.time_ms).sum();
    Some(Ideal {
        time_ms,
        gain_ms: best_lap.time_ms - time_ms,
        sectors,
    })
}
