//! Un son en mono, et sa lecture ou son écriture au format WAV.

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Clip {
    pub rate: u32,
    /// Entre -1 et 1.
    pub samples: Vec<f32>,
}

/// En dessous, on considère que c'est du silence.
const SILENCE: f32 = 0.01;
/// Silence gardé de chaque côté, en secondes.
const MARGIN: f32 = 0.04;
const PEAK: f32 = 0.9;

impl Clip {
    pub fn duration_ms(&self) -> u32 {
        (self.samples.len() as u64 * 1_000 / u64::from(self.rate.max(1))) as u32
    }

    /// Enlève les silences du début et de la fin, qui prendraient la place
    /// d'une phrase entre deux virages.
    pub fn trim(mut self) -> Self {
        let loud = |s: &f32| s.abs() > SILENCE;
        let margin = (self.rate as f32 * MARGIN) as usize;
        let Some(end) = self.samples.iter().rposition(loud) else {
            return self;
        };
        let start = self.samples.iter().position(loud).unwrap_or(0);
        self.samples
            .truncate((end + margin).min(self.samples.len()));
        self.samples.drain(..start.saturating_sub(margin));
        self
    }

    /// Toutes les phrases sortent aussi fort.
    pub fn level(mut self) -> Self {
        let peak = self.samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        if peak > 0.0 {
            self.samples.iter_mut().for_each(|s| *s *= PEAK / peak);
        }
        self
    }

    /// Lit un WAV en 16 bits. `None` pour un autre format.
    pub fn from_wav(bytes: &[u8]) -> Option<Self> {
        let u16_at =
            |b: &[u8], i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?));
        let u32_at =
            |b: &[u8], i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
        if bytes.get(..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
            return None;
        }
        let (mut at, mut rate, mut channels) = (12, 0, 0);
        loop {
            let size = u32_at(bytes, at + 4)? as usize;
            let body = &bytes[at + 8..];
            match bytes.get(at..at + 4)? {
                b"fmt " => {
                    channels = usize::from(u16_at(body, 2)?);
                    rate = u32_at(body, 4)?;
                    if u16_at(body, 14)? != 16 || channels == 0 {
                        return None;
                    }
                }
                b"data" if channels > 0 => {
                    let samples = body[..size.min(body.len())]
                        .chunks_exact(2 * channels)
                        .map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / 32_768.0)
                        .collect();
                    return Some(Clip { rate, samples });
                }
                _ => {}
            }
            // Un bloc de taille impaire est suivi d'un octet vide.
            at += 8 + size + size % 2;
        }
    }

    pub fn to_wav(&self) -> Vec<u8> {
        let size = self.samples.len() as u32 * 2;
        let mut wav = Vec::with_capacity(44 + size as usize);
        wav.extend(b"RIFF");
        wav.extend((36 + size).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16_u32.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(self.rate.to_le_bytes());
        wav.extend((self.rate * 2).to_le_bytes());
        wav.extend(2_u16.to_le_bytes());
        wav.extend(16_u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(size.to_le_bytes());
        for s in &self.samples {
            wav.extend(((s.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes());
        }
        wav
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relit_ce_qu_il_ecrit() {
        let clip = Clip {
            rate: 16_000,
            samples: vec![0.0, 0.5, -0.5, 1.0],
        };
        let back = Clip::from_wav(&clip.to_wav()).unwrap();
        assert_eq!(back.rate, 16_000);
        for (a, b) in clip.samples.iter().zip(&back.samples) {
            assert!((a - b).abs() < 0.001);
        }
        assert_eq!(Clip::from_wav(b"RIFF"), None);
        assert_eq!(Clip::from_wav(&clip.to_wav()[..30]), None);
    }

    #[test]
    fn enleve_les_silences_du_bord() {
        let mut samples = vec![0.0; 3_000];
        samples[1_000..2_000].fill(0.5);
        let clip = Clip {
            rate: 1_000,
            samples,
        }
        .trim()
        .level();
        assert_eq!(clip.duration_ms(), 1_079);
        assert_eq!(clip.samples[500], 0.9);
    }
}
