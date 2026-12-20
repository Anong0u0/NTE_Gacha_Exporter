mod edge;
mod frame;
mod ncc;
mod scale;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use image::RgbaImage;

use crate::error::{AutomationError, AutomationResult};
use crate::model::{Point, Rect, Size, TemplateMatch};
use crate::profile::{TemplateSpec, template_bytes};

use self::edge::gradient_magnitude;
pub(crate) use self::frame::MatchFrame;
use self::ncc::{
    IntegralPlane, Plane, PreparedPlane, SearchGrid, normalized_cross_correlation_prepared,
};
use self::scale::{CANDIDATE_SCALES, resize_template, scaled_size};

#[derive(Debug, Clone)]
pub struct ImageTemplateMatcher {
    templates: BTreeMap<&'static str, PreparedTemplate>,
}

#[derive(Debug, Clone)]
struct PreparedTemplate {
    spec: TemplateSpec,
    scales: OnceLock<Option<Vec<PreparedTemplateScale>>>,
}

#[derive(Debug, Clone)]
struct PreparedTemplateScale {
    size: Size,
    scale: f32,
    gray: PreparedPlane,
    edge: PreparedPlane,
}

impl ImageTemplateMatcher {
    pub fn new(specs: BTreeMap<&'static str, TemplateSpec>) -> Self {
        let templates = specs
            .into_iter()
            .map(|(name, spec)| {
                let scales = OnceLock::new();
                (name, PreparedTemplate { spec, scales })
            })
            .collect();
        Self { templates }
    }

    fn template(&self, name: &str) -> AutomationResult<&PreparedTemplate> {
        self.templates
            .get(name)
            .ok_or_else(|| AutomationError::message(format!("unknown template: {name}")))
    }

    pub fn verify(&self, name: &str, screen_image: &RgbaImage) -> AutomationResult<TemplateMatch> {
        self.match_template(name, screen_image)
    }

    pub fn find(&self, name: &str, screen_image: &RgbaImage) -> AutomationResult<TemplateMatch> {
        self.match_template(name, screen_image)
    }

    pub fn search_rect(&self, name: &str, screen_size: Size) -> AutomationResult<Rect> {
        let spec = &self.template(name)?.spec;
        Ok(spec.rect.expand(spec.search_padding).clamp(screen_size))
    }

    pub fn verify_in_rect(
        &self,
        name: &str,
        screen_image: &RgbaImage,
        screen_rect: Rect,
    ) -> AutomationResult<TemplateMatch> {
        self.best_in_rect(name, screen_image, screen_rect)
            .and_then(require_match)
    }

    pub(crate) fn verify_in_frame(
        &self,
        name: &str,
        frame: &MatchFrame,
        search: Rect,
    ) -> AutomationResult<TemplateMatch> {
        self.best_in_frame(name, frame, search)
            .and_then(require_match)
    }

    pub(crate) fn best_in_frame(
        &self,
        name: &str,
        frame: &MatchFrame,
        search: Rect,
    ) -> AutomationResult<TemplateMatch> {
        let local = Rect {
            x: search.x - frame.origin.x,
            y: search.y - frame.origin.y,
            ..search
        };
        self.best_match(name, frame, local, search)
    }

    pub fn find_in_rect(
        &self,
        name: &str,
        screen_image: &RgbaImage,
        screen_rect: Rect,
    ) -> AutomationResult<TemplateMatch> {
        self.best_in_rect(name, screen_image, screen_rect)
            .and_then(require_match)
    }

    pub fn observe_in_rect(
        &self,
        name: &str,
        screen_image: &RgbaImage,
        screen_rect: Rect,
    ) -> AutomationResult<Option<TemplateMatch>> {
        let matched = self.best_in_rect(name, screen_image, screen_rect)?;
        Ok(matched.matched.then_some(matched))
    }

    fn match_template(
        &self,
        name: &str,
        screen_image: &RgbaImage,
    ) -> AutomationResult<TemplateMatch> {
        let screen_size = Size {
            width: screen_image.width(),
            height: screen_image.height(),
        };
        let search = self.search_rect(name, screen_size)?;
        self.verify_in_frame(name, &MatchFrame::new(screen_image, search), search)
    }

    fn best_in_rect(
        &self,
        name: &str,
        screen_image: &RgbaImage,
        screen_rect: Rect,
    ) -> AutomationResult<TemplateMatch> {
        let local = Rect {
            x: 0,
            y: 0,
            width: screen_image.width(),
            height: screen_image.height(),
        };
        self.best_match(
            name,
            &MatchFrame::new(screen_image, local),
            local,
            screen_rect,
        )
    }

    fn best_match(
        &self,
        name: &str,
        frame: &MatchFrame,
        search_rect: Rect,
        searched_rect: Rect,
    ) -> AutomationResult<TemplateMatch> {
        let prepared = self.template(name)?;
        let spec = &prepared.spec;
        let scales = prepared
            .scales
            .get_or_init(|| prepare_scales(spec).ok())
            .as_deref()
            .ok_or_else(|| AutomationError::message(format!("template not prepared: {name}")))?;

        let mut best: Option<TemplateMatch> = None;
        for scale in scales {
            if scale.size.width > search_rect.width || scale.size.height > search_rect.height {
                continue;
            }
            let (local_point, edge_score, gray_score, candidate_count) =
                best_position(frame, scale, search_rect);
            let point = Point {
                x: local_point.x + searched_rect.x - search_rect.x,
                y: local_point.y + searched_rect.y - search_rect.y,
            };
            let matched =
                edge_score >= spec.edge_threshold(name) && gray_score >= spec.gray_floor(name);
            let candidate = TemplateMatch {
                name: name.to_string(),
                matched,
                edge_score,
                gray_score,
                point,
                size: scale.size,
                scale: scale.scale,
                searched_rect,
                candidate_count,
            };
            if best
                .as_ref()
                .is_none_or(|current| better_match(&candidate, current, spec, name))
            {
                best = Some(candidate);
            }
            if best
                .as_ref()
                .is_some_and(|current| high_confidence_match(current, spec, name))
            {
                break;
            }
        }

        best.ok_or_else(|| {
            AutomationError::message(format!(
                "template search area is smaller than template: {name}"
            ))
        })
    }
}

fn require_match(found: TemplateMatch) -> AutomationResult<TemplateMatch> {
    if found.matched {
        Ok(found)
    } else {
        Err(AutomationError::message(format!(
            "screen template not found: {} edge={:.3} gray={:.3} at={},{} scale={:.2}",
            found.name,
            found.edge_score,
            found.gray_score,
            found.point.x,
            found.point.y,
            found.scale
        )))
    }
}

fn prepare_scales(spec: &TemplateSpec) -> AutomationResult<Vec<PreparedTemplateScale>> {
    let template = load_template_image(spec)?;
    let scales = CANDIDATE_SCALES
        .iter()
        .map(|scale| {
            let size = scaled_size(spec.rect.size(), *scale);
            let resized = resize_template(&template, size);
            let gray_plane = Plane::from_rgba(&resized);
            let edge_plane = gradient_magnitude(&gray_plane);
            PreparedTemplateScale {
                size,
                scale: *scale,
                gray: PreparedPlane::new(gray_plane),
                edge: PreparedPlane::new(edge_plane),
            }
        })
        .collect();
    Ok(scales)
}

fn load_template_image(spec: &TemplateSpec) -> AutomationResult<RgbaImage> {
    let bytes = template_bytes(spec.file)
        .ok_or_else(|| AutomationError::message(format!("template not bundled: {}", spec.file)))?;
    Ok(nte_image::decode_png(bytes)?)
}

fn best_position(
    frame: &MatchFrame,
    scale: &PreparedTemplateScale,
    search_rect: Rect,
) -> (Point, f32, f32, u64) {
    let template_edge = &scale.edge;
    let step = coarse_step(template_edge.width.min(template_edge.height));
    let max_x = search_rect.right() - template_edge.width as i32;
    let max_y = search_rect.bottom() - template_edge.height as i32;
    let mut best_point = Point {
        x: search_rect.x,
        y: search_rect.y,
    };
    let mut best_score = -1.0;
    let mut candidate_count = 0_u64;

    let grid = SearchGrid::new(&frame.edge, template_edge, search_rect, step);
    let columns = positions(search_rect.x, max_x, step);
    let count = (max_x - search_rect.x) as usize / step + 1;
    let mut sums = vec![0.0; count];
    let mut energies = Vec::with_capacity(columns.len());

    'coarse: for y in positions(search_rect.y, max_y, step) {
        energies.clear();
        energies.extend(columns.iter().map(|&x| {
            frame.edge_integral.variance_sum(
                x as usize,
                y as usize,
                template_edge.width,
                template_edge.height,
            )
        }));
        if template_edge.energy <= f32::EPSILON || energies.iter().all(|v| *v <= f32::EPSILON) {
            candidate_count += columns.len() as u64;
            continue;
        }
        grid.numerators((y - search_rect.y) as usize, &mut sums);
        for (index, (&x, &energy)) in columns.iter().zip(&energies).enumerate() {
            candidate_count += 1;
            if energy <= f32::EPSILON {
                continue;
            }
            let score = if let Some(&sum) = sums.get(index) {
                template_edge.normalize(sum, energy)
            } else {
                // The right edge is always searched, even when it is off the grid.
                normalized_cross_correlation_prepared(
                    &frame.edge,
                    &frame.edge_integral,
                    template_edge,
                    x as usize,
                    y as usize,
                )
            };
            if score > best_score {
                best_score = score;
                best_point = Point { x, y };
                if best_score >= 0.80 {
                    break 'coarse;
                }
            }
        }
    }

    let refine_left = (best_point.x - step as i32 - 2).max(search_rect.x);
    let refine_top = (best_point.y - step as i32 - 2).max(search_rect.y);
    let refine_right = (best_point.x + step as i32 + 2).min(max_x);
    let refine_bottom = (best_point.y + step as i32 + 2).min(max_y);
    let mut best_gray = normalized_cross_correlation_prepared(
        &frame.gray,
        &frame.gray_integral,
        &scale.gray,
        best_point.x as usize,
        best_point.y as usize,
    );
    let mut best_quality = match_quality(best_score, best_gray);
    let refine = Rect {
        x: refine_left,
        y: refine_top,
        width: (refine_right - refine_left) as u32 + template_edge.width as u32,
        height: (refine_bottom - refine_top) as u32 + template_edge.height as u32,
    };
    let edges = SearchGrid::new(&frame.edge, template_edge, refine, 1);
    let grays = SearchGrid::new(&frame.gray, &scale.gray, refine, 1);
    let mut edge_row = vec![0.0; (refine_right - refine_left + 1) as usize];
    let mut gray_row = vec![0.0; edge_row.len()];
    for y in refine_top..=refine_bottom {
        edges.numerators((y - refine_top) as usize, &mut edge_row);
        grays.numerators((y - refine_top) as usize, &mut gray_row);
        for (index, (&edge, &gray)) in edge_row.iter().zip(&gray_row).enumerate() {
            candidate_count += 1;
            let x = refine_left + index as i32;
            let normalize = |numerator: f32, integral: &IntegralPlane, template: &PreparedPlane| {
                let energy =
                    integral.variance_sum(x as usize, y as usize, template.width, template.height);
                template.normalize(numerator, energy)
            };
            let edge_score = normalize(edge, &frame.edge_integral, template_edge);
            let gray_score = normalize(gray, &frame.gray_integral, &scale.gray);
            let quality = match_quality(edge_score, gray_score);
            if quality > best_quality {
                best_score = edge_score;
                best_gray = gray_score;
                best_quality = quality;
                best_point = Point { x, y };
            }
        }
    }

    (best_point, best_score, best_gray, candidate_count)
}

fn better_match(
    candidate: &TemplateMatch,
    current: &TemplateMatch,
    spec: &TemplateSpec,
    name: &str,
) -> bool {
    let candidate_quality = candidate.edge_score + candidate.gray_score * 0.25;
    let current_quality = current.edge_score + current.gray_score * 0.25;
    if (candidate_quality - current_quality).abs() > 0.01 {
        return candidate_quality > current_quality;
    }
    let expected = spec.rect.center();
    distance_sq(candidate.point, expected) < distance_sq(current.point, expected)
        || (candidate.matched && !current.matched)
        || (candidate.edge_score >= spec.edge_threshold(name)
            && current.edge_score < spec.edge_threshold(name))
}

fn high_confidence_match(candidate: &TemplateMatch, spec: &TemplateSpec, name: &str) -> bool {
    candidate.matched
        && candidate.edge_score >= spec.edge_threshold(name) + 0.20
        && candidate.gray_score >= 0.90
}

fn coarse_step(template_min: usize) -> usize {
    (template_min / 20).clamp(1, 6)
}

fn positions(start: i32, stop: i32, step: usize) -> Vec<i32> {
    if stop <= start {
        return vec![start];
    }
    let mut out = (start..=stop).step_by(step.max(1)).collect::<Vec<_>>();
    if out.last().copied() != Some(stop) {
        out.push(stop);
    }
    out
}

fn distance_sq(left: Point, right: Point) -> i64 {
    let dx = i64::from(left.x - right.x);
    let dy = i64::from(left.y - right.y);
    dx * dx + dy * dy
}

fn match_quality(edge_score: f32, gray_score: f32) -> f32 {
    edge_score + gray_score * 0.35
}

#[cfg(test)]
mod tests;
