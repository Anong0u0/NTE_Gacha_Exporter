use std::borrow::Cow;
use std::io::Cursor;

use image::{DynamicImage, ImageDecoder, Limits, RgbaImage, codecs::png::PngDecoder};
use wide::{CmpGe, f32x4, i32x4, u8x16};

// Zero-extend four consecutive RGBA bytes to four 32-bit lanes.
fn unpack(rgba: &[u8]) -> f32x4 {
    let mut bytes = [0; 16];
    bytes[..4].copy_from_slice(rgba);
    let words = u8x16::unpack_low(u8x16::new(bytes), u8x16::ZERO);
    let dwords = u8x16::unpack_low(words, u8x16::ZERO);
    let lanes: i32x4 = bytemuck::cast(dwords);
    let channels = lanes.to_array().map(i32::from_le);
    i32x4::new(channels).round_float()
}

fn pack(sum: f32x4) -> [u8; 4] {
    // Mask values below 0.5 before addition. The preceding float rounds up to 1.0 otherwise.
    let half = f32x4::splat(0.5);
    let rounded = sum.cmp_ge(half).blend(sum + half, f32x4::ZERO);
    rounded
        .min(f32x4::splat(255.0))
        .trunc_int()
        .to_array()
        .map(|n| n as u8)
}

pub fn decode_png(bytes: &[u8]) -> image::ImageResult<RgbaImage> {
    // Match ImageReader's allocation limits without a boxed multi-format decoder.
    let mut limits = Limits::default();
    let mut png = PngDecoder::with_limits(Cursor::new(bytes), limits.clone())?;
    limits.reserve(png.total_bytes())?;
    png.set_limits(limits)?;
    Ok(DynamicImage::from_decoder(png)?.into_rgba8())
}

#[derive(Clone, Copy)]
pub enum Filter {
    Triangle,
    Lanczos3,
}

fn sinc(t: f32) -> f32 {
    if t == 0.0 {
        return 1.0;
    }
    let x = t * std::f32::consts::PI;
    x.sin() / x
}

struct Kernel {
    indices: Vec<(usize, std::ops::Range<usize>)>,
    weights: Vec<f32>,
}

impl Kernel {
    fn new(source: u32, dest: u32, filter: Filter) -> Self {
        let ratio = source as f32 / dest as f32;
        let scale = ratio.max(1.0);
        let support = match filter {
            Filter::Triangle => 1.0,
            Filter::Lanczos3 => 3.0,
        };
        let radius = scale * support;
        let mut indices = Vec::with_capacity(dest as usize);
        let mut weights = Vec::with_capacity(dest as usize * (2 * radius.ceil() as usize + 1));
        for out in 0..dest {
            let center = (out as f32 + 0.5) * ratio;
            let start = (center - radius).floor() as usize;
            let end = ((center + radius).ceil() as usize).min(source as usize);
            let first = weights.len();
            for i in start..end {
                let t = (i as f32 - (center - 0.5)) / scale;
                weights.push(match filter {
                    Filter::Triangle => (1.0 - t.abs()).max(0.0),
                    Filter::Lanczos3 if t.abs() < 3.0 => sinc(t) * sinc(t / 3.0),
                    Filter::Lanczos3 => 0.0,
                });
            }
            let sum: f32 = weights[first..].iter().sum();
            for w in &mut weights[first..] {
                *w /= sum;
            }
            indices.push((start, first..weights.len()));
        }
        Self { indices, weights }
    }

    fn iter(&self) -> impl Iterator<Item = (usize, &[f32])> {
        self.indices
            .iter()
            .map(|(start, range)| (*start, &self.weights[range.clone()]))
    }
}

// Accumulate one scanline in RGBA order. Preserve image's vertical then horizontal
// weighting and rounding so template matches and WebP content hashes stay identical.
pub fn resize(img: &RgbaImage, width: u32, height: u32, filter: Filter) -> Cow<'_, RgbaImage> {
    if img.dimensions() == (width, height) {
        return Cow::Borrowed(img);
    }
    let stride = img.width() as usize;
    let mut out = RgbaImage::new(width, height);
    let mut row = vec![f32x4::ZERO; stride];
    let xs = Kernel::new(img.width(), width, filter);
    let ys = Kernel::new(img.height(), height, filter);
    for ((start, weights), result) in ys.iter().zip(out.rows_mut()) {
        row.fill(f32x4::ZERO);
        let source = img.as_raw()[start * stride * 4..].chunks_exact(stride * 4);
        for (&weight, line) in weights.iter().zip(source) {
            for (pixel, rgba) in row.iter_mut().zip(line.chunks_exact(4)) {
                *pixel += unpack(rgba) * weight;
            }
        }
        for ((offset, kernel), pixel) in xs.iter().zip(result) {
            let mut sum = f32x4::ZERO;
            for (&w, &color) in kernel.iter().zip(&row[offset..]) {
                sum += color * w;
            }
            pixel.0 = pack(sum);
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, imageops};

    #[test]
    fn channels_round_like_image_before_webp_encoding() {
        let below_half = f32::from_bits(0.5_f32.to_bits() - 1);
        let values = [below_half, 0.5, 254.5, 261.0];
        assert_eq!(pack(f32x4::new(values)), values.map(|x| x.round() as u8));
    }

    #[test]
    fn resizing_matches_reference_pixels_for_templates_and_webp_inputs() {
        for (w, h, x, y) in [
            (57, 41, 55, 40),
            (43, 38, 46, 41),
            (40, 40, 40, 40),
            (257, 139, 67, 37),
            (73, 127, 52, 90),
            (5, 1, 1, 1),
            (1, 7, 1, 4),
        ] {
            let input = RgbaImage::from_fn(w, h, |i, j| {
                Rgba([
                    (i * 53 + j * 7) as u8,
                    (i * j) as u8,
                    (j * 131) as u8,
                    ((i + j) % 3 * 127) as u8,
                ])
            });
            for (filter, oracle) in [
                (Filter::Lanczos3, imageops::FilterType::Lanczos3),
                (Filter::Triangle, imageops::FilterType::Triangle),
            ] {
                let expected = imageops::resize(&input, x, y, oracle);
                let actual = resize(&input, x, y, filter);
                assert_eq!(actual.as_ref(), &expected, "{w}x{h} -> {x}x{y} {oracle:?}");
            }
        }
    }
}
