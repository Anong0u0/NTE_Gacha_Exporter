use image::{Rgba, RgbaImage};

use super::edge::gradient_row;
use super::ncc::{IntegralPlane, Plane, gray};
use crate::model::{Point, Rect, Size};

pub(crate) struct MatchFrame {
    pub(super) origin: Point,
    pub(super) gray: Plane,
    pub(super) edge: Plane,
    pub(super) gray_integral: IntegralPlane,
    pub(super) edge_integral: IntegralPlane,
}

impl MatchFrame {
    // The sums start at the screen origin. Gradients need one extra pixel
    // below and to the right, unless the search reaches the screen edge.
    pub(crate) fn bounds(search: Rect, size: Size) -> Rect {
        Rect {
            x: 0,
            y: 0,
            width: (search.right() as u32 + 1).min(size.width),
            height: (search.bottom() as u32 + 1).min(size.height),
        }
    }

    pub(crate) fn new(image: &RgbaImage, search: Rect) -> Self {
        let bounds = Rect {
            x: 0,
            y: 0,
            width: image.width(),
            height: image.height(),
        };
        let rows = image.rows().map(|row| row.map(gray));
        Self::from_rows(rows, bounds, search)
    }

    pub(crate) fn from_bgra(pixels: &[[u8; 4]], bounds: Rect, search: Rect) -> Self {
        let rows = pixels
            .chunks_exact(bounds.width as usize)
            .map(|row| row.iter().map(|&[b, g, r, _]| gray(&Rgba([r, g, b, 255]))));
        Self::from_rows(rows, bounds, search)
    }

    fn from_rows(
        mut source: impl Iterator<Item = impl Iterator<Item = f32>>,
        bounds: Rect,
        search: Rect,
    ) -> Self {
        let width = ((search.right() - bounds.x) as usize + 1).min(bounds.width as usize);
        let height = search.height as usize;
        let top = (search.y - bounds.y) as usize;
        let mut frame = Self {
            origin: Point {
                x: bounds.x,
                y: search.y,
            },
            gray: Plane::with_capacity(width, height),
            edge: Plane::with_capacity(width, height),
            gray_integral: IntegralPlane::new(width, height),
            edge_integral: IntegralPlane::new(width, height),
        };

        let mut up = vec![0.; width];
        let mut row = vec![0.; width];
        let mut down = vec![0.; width];
        let mut edge = vec![0.; width];
        let mut read = |target: &mut [f32]| {
            let Some(pixels) = source.next() else {
                return false;
            };
            for (value, pixel) in target.iter_mut().zip(pixels) {
                *value = pixel / 255.0;
            }
            true
        };
        read(&mut row);
        for y in 0..top + height {
            if read(&mut down) && y > 0 {
                gradient_row(&up, &row, &down, &mut edge);
            } else {
                edge.fill(0.0);
            }
            let dest = (y + 1).saturating_sub(top);
            frame.gray_integral.accumulate(&row, dest);
            frame.edge_integral.accumulate(&edge, dest);
            if y >= top {
                frame.gray.data.extend_from_slice(&row);
                frame.edge.data.extend_from_slice(&edge);
            }
            std::mem::swap(&mut up, &mut row);
            std::mem::swap(&mut row, &mut down);
        }
        frame
    }
}
