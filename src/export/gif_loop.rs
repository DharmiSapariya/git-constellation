//! Full-canvas opaque frames with a global palette keep unchanged pixels stable.
use super::{ExportError, pixmap};
use crate::anim::{LOOP_SECONDS, Timeline};
use color_quant::NeuQuant;
use gif::{DisposalMethod, Encoder, Frame, Repeat};

const FRAMES: usize = 50;
const DELAY_CS: u16 = 12;
const MAX_PIXEL_FRAMES: u64 = 60_000_000;

pub(super) fn validate((width, height): (u32, u32), still: bool) -> Result<usize, ExportError> {
    let frames = if still { 1 } else { FRAMES };
    validate_count((width, height), frames)?;
    Ok(frames)
}

pub(crate) fn validate_count(
    (width, height): (u32, u32),
    frames: usize,
) -> Result<(), ExportError> {
    let work = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|n| n.checked_mul(frames as u64));
    if work.is_none_or(|n| n > MAX_PIXEL_FRAMES) {
        return Err(ExportError::GifBudget {
            width,
            height,
            frames,
        });
    }
    Ok(())
}

/// Remove fractional edge coverage before mapping an opaque GIF pixel.
fn opaque(pixel: tiny_skia::PremultipliedColorU8) -> [u8; 4] {
    let color = pixel.demultiply();
    [color.red(), color.green(), color.blue(), 255]
}

pub(super) fn encode(
    scene: &Timeline,
    (w, h): (u32, u32),
    scale: f32,
    frames: usize,
) -> Result<Vec<u8>, ExportError> {
    encode_frames(&scene.reference, (w, h), scale, frames, DELAY_CS, |i| {
        Ok(scene.frame(i as f64 * LOOP_SECONDS / FRAMES as f64))
    })
}

/// Use one palette and bounded raster storage for both types of GIF.
pub(crate) fn encode_frames<E: From<ExportError>>(
    reference: &str,
    (w, h): (u32, u32),
    scale: f32,
    frames: usize,
    delay: u16,
    mut svg_at: impl FnMut(usize) -> Result<String, E>,
) -> Result<Vec<u8>, E> {
    let reference = pixmap(reference, None, scale)?;
    // Sample the whole sky and extra distinct foreground colors; tiny faces and
    // labels would otherwise contribute too little to the palette.
    let pixels = reference.pixels();
    let step = pixels.len().div_ceil(100_000);
    let mut sample = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (index, &pixel) in pixels.iter().enumerate() {
        let rgba = opaque(pixel);
        let bucket = (rgba[0] >> 3, rgba[1] >> 3, rgba[2] >> 3);
        if index % step == 0 || seen.insert(bucket) {
            sample.extend_from_slice(&rgba);
        }
    }
    let palette = NeuQuant::new(3, 256, &sample);
    let failure = |e: gif::EncodingError| ExportError::Gif(e.to_string());
    let mut encoder =
        Encoder::new(Vec::new(), w as u16, h as u16, &palette.color_map_rgb()).map_err(failure)?;
    if frames > 1 {
        encoder.set_repeat(Repeat::Infinite).map_err(failure)?;
    }
    let reference_indices: Vec<u8> = pixels
        .iter()
        .map(|&p| palette.index_of(&opaque(p)) as u8)
        .collect();
    for i in 0..frames {
        let sampled;
        let image = if frames == 1 {
            &reference
        } else {
            sampled = pixmap(&svg_at(i)?, None, scale)?;
            &sampled
        };
        let indices: Vec<u8> = image
            .pixels()
            .iter()
            .zip(pixels)
            .zip(&reference_indices)
            .map(|((&actual, &base), &index)| {
                if actual == base {
                    index
                } else {
                    palette.index_of(&opaque(actual)) as u8
                }
            })
            .collect();
        let mut frame = Frame::from_indexed_pixels(w as u16, h as u16, indices, None);
        frame.delay = delay;
        frame.dispose = DisposalMethod::Keep;
        encoder.write_frame(&frame).map_err(failure)?;
    }
    Ok(encoder.into_inner().map_err(failure)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pixel_frame_budget_is_inclusive_and_overflow_safe() {
        assert_eq!(validate((1500, 800), false).unwrap(), 50);
        assert!(validate((1501, 800), false).is_err());
        assert_eq!(validate((8000, 7500), true).unwrap(), 1);
        assert!(validate((u32::MAX, u32::MAX), false).is_err());
    }
}
