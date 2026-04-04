use anyhow::Result;
use rubato::{FftFixedIn, Resampler};

pub fn resample_to_16k(samples: &[f32], original_rate: u32) -> Result<Vec<f32>> {
    if original_rate == 16000 {
        return Ok(samples.to_vec());
    }

    let target_rate: usize = 16000;
    let original_rate: usize = original_rate as usize;

    let mut resampler = FftFixedIn::<f32>::new(
        original_rate,
        target_rate,
        samples.len().max(1024),
        2,
        1,
    )?;

    let input_frames = samples.len();
    let frames_per_chunk = resampler.input_frames_next();

    let mut output = Vec::new();
    let mut offset = 0;

    while offset < input_frames {
        let end = (offset + frames_per_chunk).min(input_frames);
        let chunk = &samples[offset..end];

        let output_chunk = resampler.process(&[chunk.to_vec()], None)?;
        if let Some(first) = output_chunk.first() {
            output.extend_from_slice(first);
        }

        offset = end;
    }

    let output_chunk = resampler.process_partial::<Vec<f32>>(None, None)?;
    if let Some(first) = output_chunk.first() {
        output.extend_from_slice(first);
    }

    Ok(output)
}
