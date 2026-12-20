use std::borrow::Cow;

use image::RgbaImage;

use crate::model::Size;

pub const CANDIDATE_SCALES: &[f32] = &[1.0, 0.97, 1.03, 0.94, 1.06];

pub fn resize_template(template: &RgbaImage, size: Size) -> Cow<'_, RgbaImage> {
    nte_image::resize(
        template,
        size.width.max(1),
        size.height.max(1),
        nte_image::Filter::Triangle,
    )
}

pub fn scaled_size(base: Size, multiplier: f32) -> Size {
    Size {
        width: ((base.width as f32 * multiplier).round() as u32).max(1),
        height: ((base.height as f32 * multiplier).round() as u32).max(1),
    }
}
