//! Format `.slt` : « SLT1 », puis un bloc zstd qui contient le nombre de
//! points, la liste des voies en JSON et les valeurs, voie par voie.
//!
//! Les voies sont nommées : on pourra en ajouter sans casser les vieux tours.

use crate::{Error, Result};
use std::io::Read;
use stintlab_core::{Sample, CHANNELS};

const MAGIC: &[u8; 4] = b"SLT1";
/// Plusieurs heures à 100 images par seconde, bien plus qu'un tour réel.
const MAX_BYTES: u64 = 512 * 1024 * 1024;

pub fn encode(samples: &[Sample]) -> Result<Vec<u8>> {
    let names = serde_json::to_vec(CHANNELS).map_err(|_| Error::Telemetry("noms des voies"))?;
    let mut raw = Vec::with_capacity(8 + names.len() + samples.len() * CHANNELS.len() * 4);
    raw.extend((samples.len() as u32).to_le_bytes());
    raw.extend((names.len() as u32).to_le_bytes());
    raw.extend(&names);
    let rows: Vec<_> = samples.iter().map(Sample::values).collect();
    for c in 0..CHANNELS.len() {
        for row in &rows {
            raw.extend(row[c].to_le_bytes());
        }
    }
    let mut out = MAGIC.to_vec();
    out.extend(zstd::bulk::compress(&raw, 6)?);
    Ok(out)
}

pub fn decode(bytes: &[u8]) -> Result<Vec<Sample>> {
    let packed = bytes
        .strip_prefix(MAGIC)
        .ok_or(Error::Telemetry("format inconnu"))?;
    let mut raw = Vec::new();
    zstd::stream::Decoder::new(packed)?
        .take(MAX_BYTES)
        .read_to_end(&mut raw)?;
    let short = || Error::Telemetry("fichier incomplet");
    let int = |at: usize| -> Result<usize> {
        let b = raw.get(at..at + 4).ok_or_else(short)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    let (count, names_len) = (int(0)?, int(4)?);
    let names: Vec<String> = serde_json::from_slice(raw.get(8..8 + names_len).ok_or_else(short)?)
        .map_err(|_| Error::Telemetry("noms des voies"))?;
    let values = &raw[8 + names_len..];
    if values.len() != count * names.len() * 4 {
        return Err(short());
    }
    let mut out = vec![Sample::default(); count];
    if count > 0 {
        for (name, column) in names.iter().zip(values.chunks_exact(count * 4)) {
            for (sample, v) in out.iter_mut().zip(column.chunks_exact(4)) {
                sample.set(name, f32::from_le_bytes([v[0], v[1], v[2], v[3]]));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour() {
        let samples: Vec<_> = (0..100)
            .map(|i| Sample {
                pos: i as f32 / 100.0,
                brake_rr: 400.0,
                ..Default::default()
            })
            .collect();
        assert_eq!(decode(&encode(&samples).unwrap()).unwrap(), samples);
        assert_eq!(decode(&encode(&[]).unwrap()).unwrap(), []);
    }

    #[test]
    fn refuse_un_fichier_abime() {
        assert!(decode(b"autre chose").is_err());
        let good = encode(&[Sample::default(); 10]).unwrap();
        assert!(decode(&good[..good.len() - 5]).is_err());
    }
}
