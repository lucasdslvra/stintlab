//! Les voix installées dans Windows, et la sortie du son.

#[cfg(windows)]
pub use imp::*;
#[cfg(not(windows))]
pub use mute::*;

#[cfg(windows)]
mod imp {
    use crate::{Clip, VoiceInfo};
    use windows::core::{Result, HSTRING};
    use windows::Media::Core::MediaSource;
    use windows::Media::Playback::MediaPlayer;
    use windows::Media::SpeechSynthesis::{SpeechSynthesizer, VoiceInformation};
    use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};

    fn french() -> Result<Vec<VoiceInformation>> {
        let all = SpeechSynthesizer::AllVoices()?;
        let is_french = |v: &VoiceInformation| {
            v.Language()
                .is_ok_and(|l| l.to_string().to_lowercase().starts_with("fr"))
        };
        Ok(all.into_iter().filter(is_french).collect())
    }

    /// Seulement les françaises : une autre lirait le français de travers.
    pub fn voices() -> Vec<VoiceInfo> {
        let info = |v: &VoiceInformation| {
            Some(VoiceInfo {
                id: v.Id().ok()?.to_string(),
                name: v.DisplayName().ok()?.to_string(),
                natural: false,
            })
        };
        french()
            .unwrap_or_default()
            .iter()
            .filter_map(info)
            .collect()
    }

    pub struct System(SpeechSynthesizer);

    impl System {
        /// `None` si cette voix n'est pas installée dans Windows.
        pub fn load(voice: &str) -> Option<Self> {
            let voices = french().ok()?;
            let wanted = voices
                .iter()
                .find(|v| v.Id().is_ok_and(|id| id.to_string() == voice))?;
            let synth = SpeechSynthesizer::new().ok()?;
            synth.SetVoice(wanted).ok()?;
            Some(System(synth))
        }

        pub fn render(&self, text: &str, rate: f32) -> Option<Clip> {
            Clip::from_wav(&self.wav(text, rate).ok()?)
        }

        fn wav(&self, text: &str, rate: f32) -> Result<Vec<u8>> {
            self.0.Options()?.SetSpeakingRate(f64::from(rate))?;
            let stream = self
                .0
                .SynthesizeTextToStreamAsync(&HSTRING::from(text))?
                .join()?;
            let size = stream.Size()? as u32;
            let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
            reader.LoadAsync(size)?.join()?;
            let mut bytes = vec![0; size as usize];
            reader.ReadBytes(&mut bytes)?;
            Ok(bytes)
        }
    }

    pub struct Player(MediaPlayer);

    impl Player {
        pub fn new() -> Option<Self> {
            let player = MediaPlayer::new().ok()?;
            // Sinon, les touches multimédia du clavier piloteraient la voix.
            player.CommandManager().ok()?.SetIsEnabled(false).ok()?;
            Some(Player(player))
        }

        pub fn play(&self, clip: &Clip, volume: f32) {
            // Une phrase ratée n'arrête pas les suivantes.
            let _ = self.try_play(clip, volume);
        }

        fn try_play(&self, clip: &Clip, volume: f32) -> Result<()> {
            let stream = InMemoryRandomAccessStream::new()?;
            let writer = DataWriter::CreateDataWriter(&stream)?;
            writer.WriteBytes(&clip.to_wav())?;
            writer.StoreAsync()?.join()?;
            writer.DetachStream()?;
            stream.Seek(0)?;
            let source = MediaSource::CreateFromStream(&stream, &HSTRING::from("audio/wav"))?;
            self.0.SetVolume(f64::from(volume.clamp(0.0, 1.0)))?;
            self.0.SetSource(&source)?;
            self.0.Play()
        }

        pub fn stop(&self) {
            let _ = self.0.Pause();
        }
    }
}

/// Ailleurs que sous Windows, rien ne sort des enceintes.
#[cfg(not(windows))]
mod mute {
    use crate::{Clip, VoiceInfo};

    pub fn voices() -> Vec<VoiceInfo> {
        Vec::new()
    }

    pub struct System;

    impl System {
        pub fn load(_: &str) -> Option<Self> {
            None
        }

        pub fn render(&self, _: &str, _: f32) -> Option<Clip> {
            None
        }
    }

    pub struct Player;

    impl Player {
        pub fn new() -> Option<Self> {
            Some(Player)
        }

        pub fn play(&self, _: &Clip, _: f32) {}

        pub fn stop(&self) {}
    }
}
