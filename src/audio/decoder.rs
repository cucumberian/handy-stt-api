use anyhow::{Context, Result};
use std::path::Path;
use std::process::Command;
use symphonia::core::audio::{AudioBufferRef, Signal};
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

const FFMPEG_ONLY_EXTS: &[&str] = &["opus", "oga"];

pub fn decode_audio_to_f32_mono(path: &Path) -> Result<Vec<f32>> {
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();

    if FFMPEG_ONLY_EXTS.contains(&ext.as_str()) {
        return decode_with_ffmpeg(path);
    }

    if ext == "wav" {
        return decode_wav(path);
    }

    match decode_with_symphonia(path) {
        Ok(samples) => Ok(samples),
        Err(e) => {
            log::warn!("Symphonia failed, falling back to ffmpeg: {}", e);
            decode_with_ffmpeg(path)
        }
    }
}

pub fn decode_with_ffmpeg(path: &Path) -> Result<Vec<f32>> {
    let output = Command::new("ffmpeg")
        .args([
            "-i",
            path.to_str().context("Invalid path")?,
            "-f",
            "f32le",
            "-acodec",
            "pcm_f32le",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-y",
            "pipe:1",
        ])
        .output()
        .context("Failed to execute ffmpeg. Is it installed?")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow::anyhow!("ffmpeg failed: {}", stderr));
    }

    let bytes = output.stdout;
    let samples: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect();

    Ok(samples)
}

fn decode_with_symphonia(path: &Path) -> Result<Vec<f32>> {
    let file = std::fs::File::open(path)
        .with_context(|| format!("Failed to open file: {}", path.display()))?;

    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .with_context(|| format!("Failed to probe format: {}", path.display()))?;

    let mut format = probed.format;

    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| anyhow::anyhow!("No audio tracks found"))?;

    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(16000);
    let channels = track.codec_params.channels;

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .context("Failed to create decoder")?;

    let mut all_samples = Vec::new();

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(symphonia::core::errors::Error::IoError(_)) => break,
            Err(_) => break,
        };

        if packet.track_id() != track_id {
            continue;
        }

        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(_) => continue,
        };

        let channel_samples = extract_f32_mono(&decoded, channels);
        all_samples.extend(channel_samples);
    }

    if sample_rate != 16000 {
        crate::audio::resampler::resample_to_16k(&all_samples, sample_rate)
    } else {
        Ok(all_samples)
    }
}

fn decode_wav(path: &Path) -> Result<Vec<f32>> {
    let mut reader = hound::WavReader::open(path)
        .with_context(|| format!("Failed to open WAV file: {}", path.display()))?;

    let spec = reader.spec();
    let samples: Result<Vec<f32>> = reader
        .samples::<i16>()
        .map(|s| {
            let val = s.context("Failed to read WAV sample")?;
            Ok(val as f32 / i16::MAX as f32)
        })
        .collect();

    let samples = samples?;

    let samples = if spec.channels == 2 {
        samples
            .chunks(2)
            .map(|chunk| (chunk[0] + chunk[1]) / 2.0)
            .collect()
    } else {
        samples
    };

    let samples = if spec.sample_rate != 16000 {
        crate::audio::resampler::resample_to_16k(&samples, spec.sample_rate)?
    } else {
        samples
    };

    Ok(samples)
}

fn extract_f32_mono(
    buffer: &AudioBufferRef,
    channels: Option<symphonia::core::audio::Channels>,
) -> Vec<f32> {
    let channel_count = channels.map(|c| c.count()).unwrap_or(1);
    let is_stereo = channel_count >= 2;

    match buffer {
        AudioBufferRef::U8(buf) => {
            if is_stereo {
                let ch0 = buf.chan(0);
                let ch1 = buf.chan(1);
                ch0.iter()
                    .zip(ch1.iter())
                    .map(|(&a, &b)| ((a as f32 + b as f32) / 2.0) / u8::MAX as f32)
                    .collect()
            } else {
                buf.chan(0)
                    .iter()
                    .map(|&s| s as f32 / u8::MAX as f32)
                    .collect()
            }
        }
        AudioBufferRef::U16(buf) => {
            if is_stereo {
                let ch0 = buf.chan(0);
                let ch1 = buf.chan(1);
                ch0.iter()
                    .zip(ch1.iter())
                    .map(|(&a, &b)| ((a as f32 + b as f32) / 2.0) / u16::MAX as f32)
                    .collect()
            } else {
                buf.chan(0)
                    .iter()
                    .map(|&s| s as f32 / u16::MAX as f32)
                    .collect()
            }
        }
        AudioBufferRef::S16(buf) => {
            if is_stereo {
                let ch0 = buf.chan(0);
                let ch1 = buf.chan(1);
                ch0.iter()
                    .zip(ch1.iter())
                    .map(|(&a, &b)| ((a as f32 + b as f32) / 2.0) / i16::MAX as f32)
                    .collect()
            } else {
                buf.chan(0)
                    .iter()
                    .map(|&s| s as f32 / i16::MAX as f32)
                    .collect()
            }
        }
        AudioBufferRef::S32(buf) => {
            if is_stereo {
                let ch0 = buf.chan(0);
                let ch1 = buf.chan(1);
                ch0.iter()
                    .zip(ch1.iter())
                    .map(|(&a, &b)| ((a as f32 + b as f32) / 2.0) / i32::MAX as f32)
                    .collect()
            } else {
                buf.chan(0)
                    .iter()
                    .map(|&s| s as f32 / i32::MAX as f32)
                    .collect()
            }
        }
        AudioBufferRef::F32(buf) => {
            if is_stereo {
                let ch0 = buf.chan(0);
                let ch1 = buf.chan(1);
                ch0.iter()
                    .zip(ch1.iter())
                    .map(|(&a, &b)| (a + b) / 2.0)
                    .collect()
            } else {
                buf.chan(0).to_vec()
            }
        }
        AudioBufferRef::F64(buf) => {
            if is_stereo {
                let ch0 = buf.chan(0);
                let ch1 = buf.chan(1);
                ch0.iter()
                    .zip(ch1.iter())
                    .map(|(&a, &b)| ((a + b) / 2.0) as f32)
                    .collect()
            } else {
                buf.chan(0).iter().map(|&s| s as f32).collect()
            }
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn test_file(name: &str) -> PathBuf {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests");
        path.push(name);
        path
    }

    #[test]
    fn test_decode_wav() {
        let path = test_file("test.wav");
        if !path.exists() {
            println!("Skipping test_decode_wav: test.wav not found");
            return;
        }
        let samples = decode_audio_to_f32_mono(&path).unwrap();
        assert!(!samples.is_empty(), "WAV should produce samples");
        assert!(
            samples.len() > 1000,
            "WAV should produce enough samples, got {}",
            samples.len()
        );
        assert!(
            samples.iter().all(|&s| s >= -1.0 && s <= 1.0),
            "Samples should be in [-1.0, 1.0] range"
        );
    }

    #[test]
    fn test_decode_mp3() {
        let path = test_file("test.mp3");
        if !path.exists() {
            println!("Skipping test_decode_mp3: test.mp3 not found");
            return;
        }
        let samples = decode_audio_to_f32_mono(&path).unwrap();
        assert!(!samples.is_empty(), "MP3 should produce samples");
        assert!(
            samples.iter().all(|&s| s >= -1.0 && s <= 1.0),
            "Samples should be in [-1.0, 1.0] range"
        );
    }

    #[test]
    fn test_decode_ogg_opus() {
        let path = test_file("test.ogg");
        if !path.exists() {
            println!("Skipping test_decode_ogg_opus: test.ogg not found");
            return;
        }

        let samples = decode_audio_to_f32_mono(&path).unwrap();

        assert!(!samples.is_empty(), "OGG/Opus should produce samples");
        assert!(
            samples.len() > 100,
            "OGG/Opus should produce enough samples, got {}",
            samples.len()
        );
        assert!(
            samples.iter().all(|&s| s >= -1.0 && s <= 1.0),
            "Samples should be in [-1.0, 1.0] range"
        );
    }

    #[test]
    fn test_decode_nonexistent_file() {
        let path = test_file("does_not_exist.wav");
        let result = decode_audio_to_f32_mono(&path);
        assert!(result.is_err(), "Should fail for non-existent file");
    }
}
