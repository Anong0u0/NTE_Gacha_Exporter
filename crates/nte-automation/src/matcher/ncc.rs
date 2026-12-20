use std::borrow::Cow;

use image::{Rgba, RgbaImage};

use crate::model::Rect;

#[derive(Debug, Clone)]
pub struct Plane {
    pub width: usize,
    pub height: usize,
    pub data: Vec<f32>,
}

impl Plane {
    pub fn from_rgba(image: &RgbaImage) -> Self {
        let width = image.width() as usize;
        let height = image.height() as usize;
        let data = image
            .pixels()
            .map(|pixel| gray(pixel) / 255.0)
            .collect::<Vec<_>>();
        Self {
            width,
            height,
            data,
        }
    }

    pub(super) fn with_capacity(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            data: Vec::with_capacity(width * height),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PreparedPlane {
    pub width: usize,
    pub height: usize,
    pub zero_mean: Vec<f32>,
    pub energy: f32,
}

impl PreparedPlane {
    pub(super) fn normalize(&self, numerator: f32, screen_energy: f32) -> f32 {
        if self.energy <= f32::EPSILON || screen_energy <= f32::EPSILON {
            return -1.0;
        }
        (numerator / (screen_energy * self.energy).sqrt()).clamp(-1.0, 1.0)
    }

    pub fn new(plane: Plane) -> Self {
        let count = (plane.width * plane.height).max(1) as f32;
        let mean = plane.data.iter().copied().sum::<f32>() / count;
        let mut energy = 0.0;
        let zero_mean = plane
            .data
            .into_iter()
            .map(|value| {
                let delta = value - mean;
                energy += delta * delta;
                delta
            })
            .collect::<Vec<_>>();
        Self {
            width: plane.width,
            height: plane.height,
            zero_mean,
            energy,
        }
    }
}

#[derive(Debug, Clone)]
pub struct IntegralPlane {
    width: usize,
    sum: Vec<f32>,
    sum_sq: Vec<f32>,
}

impl IntegralPlane {
    pub(super) fn new(width: usize, height: usize) -> Self {
        let width = width + 1;
        let length = width * (height + 1);
        Self {
            width,
            sum: vec![0.0; length],
            sum_sq: vec![0.0; length],
        }
    }

    // Rows above the search area accumulate in row zero. Their f32 rounding
    // affects low-contrast matches even though the pixels are never searched.
    pub(super) fn accumulate(&mut self, row: &[f32], y: usize) {
        let mut row_sum = 0.0;
        let mut row_sum_sq = 0.0;
        let dest = y * self.width + 1;
        let above = y.saturating_sub(1) * self.width + 1;
        for (x, &value) in row.iter().enumerate() {
            row_sum += value;
            row_sum_sq += value * value;
            self.sum[dest + x] = self.sum[above + x] + row_sum;
            self.sum_sq[dest + x] = self.sum_sq[above + x] + row_sum_sq;
        }
    }

    fn rect_sum(values: &[f32], width: usize, x: usize, y: usize, w: usize, h: usize) -> f32 {
        let left = x;
        let top = y;
        let right = x + w;
        let bottom = y + h;
        values[bottom * width + right] + values[top * width + left]
            - values[top * width + right]
            - values[bottom * width + left]
    }

    pub fn variance_sum(&self, x: usize, y: usize, w: usize, h: usize) -> f32 {
        let count = (w * h) as f32;
        let sum = Self::rect_sum(&self.sum, self.width, x, y, w, h);
        let sum_sq = Self::rect_sum(&self.sum_sq, self.width, x, y, w, h);
        (sum_sq - (sum * sum / count)).max(0.0)
    }
}

pub fn normalized_cross_correlation_prepared(
    screen: &Plane,
    screen_integral: &IntegralPlane,
    template: &PreparedPlane,
    x: usize,
    y: usize,
) -> f32 {
    if template.width == 0
        || template.height == 0
        || x + template.width > screen.width
        || y + template.height > screen.height
    {
        return -1.0;
    }
    if template.energy <= f32::EPSILON {
        return -1.0;
    }
    let screen_energy = screen_integral.variance_sum(x, y, template.width, template.height);
    if screen_energy <= f32::EPSILON {
        return -1.0;
    }
    let mut numerator = 0.0;
    for ty in 0..template.height {
        let screen_offset = (y + ty) * screen.width + x;
        let template_offset = ty * template.width;
        for tx in 0..template.width {
            numerator += screen.data[screen_offset + tx] * template.zero_mean[template_offset + tx];
        }
    }
    template.normalize(numerator, screen_energy)
}

pub(super) fn gray(pixel: &Rgba<u8>) -> f32 {
    pixel[0] as f32 * 0.299 + pixel[1] as f32 * 0.587 + pixel[2] as f32 * 0.114
}

// Consecutive candidates in a search row are "step" pixels apart. Packing those
// columns together lets the compiler vectorize across candidates without
// changing the order of floating-point additions within any candidate.
pub(super) struct SearchGrid<'a> {
    data: Cow<'a, [f32]>,
    stride: usize,
    offsets: Vec<usize>,
    weights: &'a [f32],
}

impl<'a> SearchGrid<'a> {
    pub(super) fn new(
        screen: &'a Plane,
        template: &'a PreparedPlane,
        rect: Rect,
        step: usize,
    ) -> Self {
        let width = rect.width as usize;
        let first = rect.y as usize * screen.width + rect.x as usize;
        let (data, stride) = if step == 1 {
            (Cow::Borrowed(&screen.data[first..]), screen.width)
        } else {
            let mut data = Vec::with_capacity(width * rect.height as usize);
            for y in 0..rect.height as usize {
                let start = first + y * screen.width;
                let row = &screen.data[start..start + width];
                for offset in 0..step.min(width) {
                    data.extend(row[offset..].iter().step_by(step).copied());
                }
            }
            (Cow::Owned(data), width)
        };
        let mut columns = vec![0; width];
        let mut index = 0;
        for offset in 0..step {
            for col in (offset..width).step_by(step) {
                columns[col] = index;
                index += 1;
            }
        }
        let mut offsets = Vec::with_capacity(template.zero_mean.len());
        for y in 0..template.height {
            offsets.extend(
                columns[..template.width]
                    .iter()
                    .map(|column| y * stride + column),
            );
        }
        Self {
            data,
            stride,
            offsets,
            weights: &template.zero_mean,
        }
    }

    pub(super) fn numerators(&self, row: usize, output: &mut [f32]) {
        let data = &self.data[row * self.stride..];
        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("avx") {
            // The runtime check above is required for CPUs without AVX.
            return unsafe { self.avx_numerators(data, output) };
        }
        self.row_numerators(data, output);
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx")]
    unsafe fn avx_numerators(&self, data: &[f32], output: &mut [f32]) {
        self.row_numerators(data, output);
    }

    #[inline(always)]
    fn row_numerators(&self, data: &[f32], output: &mut [f32]) {
        match output.len() {
            32.. => self.chunks::<32>(data, output),
            16.. => self.chunks::<16>(data, output),
            8.. => self.chunks::<8>(data, output),
            4.. => self.chunks::<4>(data, output),
            _ => self.chunks::<1>(data, output),
        }
    }

    #[inline(always)]
    fn chunks<const LANES: usize>(&self, data: &[f32], output: &mut [f32]) {
        for start in (0..output.len()).step_by(LANES) {
            // Overlap the previous block for the tail. No padding or out-of-range reads.
            let start = start.min(output.len() - LANES);
            let mut sums = [0.0; LANES];
            for (&offset, &weight) in self.offsets.iter().zip(self.weights) {
                let values = &data[start + offset..start + offset + LANES];
                for i in 0..LANES {
                    sums[i] += values[i] * weight;
                }
            }
            output[start..start + LANES].copy_from_slice(&sums);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batched_rows_match_single_position_scores_at_each_stride() {
        let plane = |width, height| Plane {
            width,
            height,
            data: (0..width * height)
                .map(|index| (index * 173 % 251) as f32 / 251.0)
                .collect(),
        };
        let screen = plane(272, 12);
        let mut integral = IntegralPlane::new(screen.width, screen.height);
        for (y, row) in screen.data.chunks_exact(screen.width).enumerate() {
            integral.accumulate(row, y + 1);
        }
        let template = PreparedPlane::new(plane(11, 7));
        for step in 1..=6 {
            for count in [1, 3, 5, 11, 17, 32, 41] {
                let rect = Rect {
                    x: 2,
                    y: 3,
                    width: (template.width + (count - 1) * step) as u32,
                    height: 9,
                };
                let grid = SearchGrid::new(&screen, &template, rect, step);
                let mut sums = vec![0.0; count];
                let mut portable = vec![0.0; count];
                grid.numerators(2, &mut sums);
                grid.row_numerators(&grid.data[2 * grid.stride..], &mut portable);
                assert_eq!(sums, portable);
                for (column, sum) in sums.into_iter().enumerate() {
                    let x = column * step + 2;
                    let energy = integral.variance_sum(x, 5, template.width, template.height);
                    let score =
                        normalized_cross_correlation_prepared(&screen, &integral, &template, x, 5);
                    assert_eq!(template.normalize(sum, energy), score);
                }
            }
        }
    }
}
