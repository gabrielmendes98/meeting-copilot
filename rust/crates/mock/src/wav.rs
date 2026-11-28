//! Just enough RIFF/WAVE parsing to tell speech from silence.

/// Peak magnitude, on 16-bit samples, below which a recording counts as silent.
/// Same threshold as `wavHasAudio` and `assertWavHasAudio` in `src/wav.ts`.
pub const SILENCE_PEAK: u32 = 120;

/// What the mock learned from an uploaded WAV file.
#[derive(Debug, Clone, PartialEq)]
pub struct WavInfo {
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub data_bytes: usize,
    /// Largest sample magnitude, scaled to the 16-bit range.
    pub peak: u32,
}

impl WavInfo {
    pub fn is_silent(&self) -> bool {
        self.peak < SILENCE_PEAK
    }

    pub fn duration_ms(&self) -> u64 {
        let frame = u64::from(self.channels.max(1)) * u64::from(self.bits_per_sample.max(8) / 8);
        let rate = u64::from(self.sample_rate) * frame;
        (self.data_bytes as u64 * 1000)
            .checked_div(rate)
            .unwrap_or(0)
    }
}

/// Parses a WAV file. Returns `None` when `bytes` does not start with a RIFF/WAVE header.
///
/// Walks the chunk list for `fmt ` and `data`; files without a usable `data` chunk fall back to
/// reading 16-bit samples after a 44-byte header, like `src/wav.ts`.
pub fn analyze(bytes: &[u8]) -> Option<WavInfo> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut format = Format {
        tag: 1,
        channels: 1,
        sample_rate: 16_000,
        bits: 16,
    };
    let mut data: Option<&[u8]> = None;
    let mut offset = 12;
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().ok()?) as usize;
        let start = offset + 8;
        let end = start.saturating_add(size).min(bytes.len());
        let body = &bytes[start..end];
        match id {
            b"fmt " if body.len() >= 16 => {
                format = Format {
                    tag: u16::from_le_bytes([body[0], body[1]]),
                    channels: u16::from_le_bytes([body[2], body[3]]),
                    sample_rate: u32::from_le_bytes([body[4], body[5], body[6], body[7]]),
                    bits: u16::from_le_bytes([body[14], body[15]]),
                };
                if format.tag == 0xFFFE && body.len() >= 26 {
                    // WAVE_FORMAT_EXTENSIBLE: the real tag is the first two bytes of the sub-format GUID.
                    format.tag = u16::from_le_bytes([body[24], body[25]]);
                }
            }
            b"data" => {
                data = Some(body);
                break;
            }
            _ => {}
        }
        // Chunks are padded to an even size.
        offset = start.saturating_add(size).saturating_add(size & 1);
    }
    let samples = match data {
        Some(body) => body,
        None => {
            format = Format {
                tag: 1,
                channels: 1,
                sample_rate: 16_000,
                bits: 16,
            };
            bytes.get(44..).unwrap_or(&[])
        }
    };
    Some(WavInfo {
        sample_rate: format.sample_rate,
        channels: format.channels,
        bits_per_sample: format.bits,
        data_bytes: samples.len(),
        peak: peak(samples, format.tag, format.bits),
    })
}

struct Format {
    tag: u16,
    channels: u16,
    sample_rate: u32,
    bits: u16,
}

fn peak(samples: &[u8], tag: u16, bits: u16) -> u32 {
    let magnitudes: Box<dyn Iterator<Item = u32>> = match (tag, bits) {
        (3, 32) => Box::new(samples.as_chunks::<4>().0.iter().map(|s| {
            let value = f32::from_le_bytes(*s);
            if value.is_finite() {
                (value.abs().min(1.0) * 32_768.0) as u32
            } else {
                0
            }
        })),
        (_, 8) => Box::new(
            samples
                .iter()
                .map(|&s| (i32::from(s) - 128).unsigned_abs() * 256),
        ),
        (_, 24) => Box::new(
            samples
                .as_chunks::<3>()
                .0
                .iter()
                .map(|s| (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 16).unsigned_abs()),
        ),
        (_, 32) => Box::new(
            samples
                .as_chunks::<4>()
                .0
                .iter()
                .map(|s| (i32::from_le_bytes(*s) >> 16).unsigned_abs()),
        ),
        _ => Box::new(
            samples
                .as_chunks::<2>()
                .0
                .iter()
                .map(|s| i32::from(i16::from_le_bytes(*s)).unsigned_abs()),
        ),
    };
    magnitudes.max().unwrap_or(0)
}

/// Builds a mono 16-bit PCM WAV file. Used by tests and handy for curl checks.
pub fn wav_bytes(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(amplitude: i16, len: usize) -> Vec<i16> {
        (0..len)
            .map(|i| if i % 2 == 0 { amplitude } else { -amplitude })
            .collect()
    }

    #[test]
    fn rejects_non_wav() {
        assert_eq!(analyze(b""), None);
        assert_eq!(
            analyze(b"ID3\x04\x00\x00\x00\x00\x00\x00\x00\x00mp3 data"),
            None
        );
        assert_eq!(analyze(b"RIFF\x00\x00\x00\x00AVI LIST"), None);
    }

    #[test]
    fn measures_peak_and_duration() {
        let info = analyze(&wav_bytes(&tone(5_000, 16_000), 16_000)).unwrap();
        assert_eq!(info.peak, 5_000);
        assert_eq!(info.sample_rate, 16_000);
        assert_eq!(info.channels, 1);
        assert_eq!(info.duration_ms(), 1_000);
        assert!(!info.is_silent());
    }

    #[test]
    fn silence_threshold_matches_the_original() {
        assert!(
            analyze(&wav_bytes(&tone(119, 800), 16_000))
                .unwrap()
                .is_silent()
        );
        assert!(
            !analyze(&wav_bytes(&tone(120, 800), 16_000))
                .unwrap()
                .is_silent()
        );
        assert!(analyze(&wav_bytes(&[], 16_000)).unwrap().is_silent());
        // -32768 must not overflow.
        assert_eq!(
            analyze(&wav_bytes(&[i16::MIN], 16_000)).unwrap().peak,
            32_768
        );
    }

    #[test]
    fn finds_data_after_extra_chunks() {
        let plain = wav_bytes(&tone(119, 100), 16_000);
        // Insert an odd-sized LIST chunk (padded) whose bytes would look loud if read as samples.
        let mut wav = plain[..36].to_vec();
        wav.extend_from_slice(b"LIST");
        wav.extend_from_slice(&5u32.to_le_bytes());
        wav.extend_from_slice(&[0xFF, 0x7F, 0xFF, 0x7F, 0xFF, 0x00]);
        wav.extend_from_slice(&plain[36..]);
        let info = analyze(&wav).unwrap();
        assert_eq!(info.data_bytes, 200);
        assert!(info.is_silent());
    }

    #[test]
    fn falls_back_to_a_44_byte_header() {
        let mut wav = wav_bytes(&tone(3_000, 10), 16_000);
        wav[36..40].copy_from_slice(b"junk");
        assert_eq!(analyze(&wav).unwrap().peak, 3_000);
    }
}
