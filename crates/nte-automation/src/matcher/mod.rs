mod edge;
mod frame;
mod ncc;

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

#[derive(Debug, Clone)]
pub struct ImageTemplateMatcher {
    templates: BTreeMap<&'static str, PreparedTemplate>,
}

#[derive(Debug, Clone)]
struct PreparedTemplate {
    spec: TemplateSpec,
    source: OnceLock<Option<TemplateSource>>,
}

#[derive(Debug, Clone)]
struct TemplateSource {
    image: RgbaImage,
    expected: SizedTemplate,
}

#[derive(Debug, Clone)]
struct SizedTemplate {
    size: Size,
    gray: PreparedPlane,
    edge: PreparedPlane,
}

impl SizedTemplate {
    fn new(image: &RgbaImage, size: Size) -> Self {
        let resized =
            nte_image::resize(image, size.width, size.height, nte_image::Filter::Triangle);
        let gray = Plane::from_rgba(&resized);
        let edge = gradient_magnitude(&gray);
        Self {
            size,
            gray: PreparedPlane::new(gray),
            edge: PreparedPlane::new(edge),
        }
    }
}

impl ImageTemplateMatcher {
    pub fn new(specs: BTreeMap<&'static str, TemplateSpec>) -> Self {
        let templates = specs
            .into_iter()
            .map(|(name, spec)| {
                let source = OnceLock::new();
                (name, PreparedTemplate { spec, source })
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
        local: Rect,
        screen: Rect,
    ) -> AutomationResult<TemplateMatch> {
        let prepared = self.template(name)?;
        let spec = &prepared.spec;
        let source = prepared
            .source
            .get_or_init(|| load_template(spec).ok())
            .as_ref()
            .ok_or_else(|| AutomationError::message(format!("template not prepared: {name}")))?;
        let size = source.expected.size;
        if size.width > local.width || size.height > local.height {
            return Err(AutomationError::message(format!(
                "template search area is smaller than template: {name}"
            )));
        }

        // A standalone crop can use its own coordinates instead of the profile's.
        let offset = |position: i32, max: u32| {
            if (0..=max as i32).contains(&position) {
                position
            } else {
                max as i32 / 2
            }
        };
        let expected = Point {
            x: local.x + offset(spec.rect.x - screen.x, local.width - size.width),
            y: local.y + offset(spec.rect.y - screen.y, local.height - size.height),
        };
        let mut search = TemplateSearch {
            frame,
            rect: local,
            edge_threshold: spec.edge_threshold(name),
            gray_floor: spec.gray_floor(name),
            candidate_count: 0,
        };
        let found = search.find(source, expected);
        Ok(TemplateMatch {
            name: name.to_string(),
            matched: search.is_match(found),
            edge_score: found.edge_score,
            gray_score: found.gray_score,
            point: Point {
                x: found.point.x + screen.x - local.x,
                y: found.point.y + screen.y - local.y,
            },
            size: found.size,
            searched_rect: screen,
            candidate_count: search.candidate_count,
        })
    }
}

fn require_match(found: TemplateMatch) -> AutomationResult<TemplateMatch> {
    if found.matched {
        Ok(found)
    } else {
        Err(AutomationError::message(format!(
            "screen template not found: {} edge={:.3} gray={:.3} at={},{} size={}x{}",
            found.name,
            found.edge_score,
            found.gray_score,
            found.point.x,
            found.point.y,
            found.size.width,
            found.size.height
        )))
    }
}

fn load_template(spec: &TemplateSpec) -> AutomationResult<TemplateSource> {
    let image = load_template_image(spec)?;
    let expected = SizedTemplate::new(&image, spec.rect.size());
    Ok(TemplateSource { image, expected })
}

fn load_template_image(spec: &TemplateSpec) -> AutomationResult<RgbaImage> {
    let bytes = template_bytes(spec.file)
        .ok_or_else(|| AutomationError::message(format!("template not bundled: {}", spec.file)))?;
    Ok(nte_image::decode_png(bytes)?)
}

#[derive(Debug, Clone, Copy)]
struct Candidate {
    point: Point,
    size: Size,
    edge_score: f32,
    gray_score: f32,
}

impl Candidate {
    fn missing(point: Point, size: Size) -> Self {
        Self {
            point,
            size,
            edge_score: -1.0,
            gray_score: -1.0,
        }
    }
}

struct TemplateSearch<'a> {
    frame: &'a MatchFrame,
    rect: Rect,
    edge_threshold: f32,
    gray_floor: f32,
    candidate_count: u64,
}

impl TemplateSearch<'_> {
    fn is_match(&self, candidate: Candidate) -> bool {
        candidate.edge_score >= self.edge_threshold && candidate.gray_score >= self.gray_floor
    }

    fn rank(&self, candidate: Candidate) -> (bool, f32) {
        (
            self.is_match(candidate),
            candidate.edge_score + candidate.gray_score * 0.35,
        )
    }

    fn find(&mut self, source: &TemplateSource, expected: Point) -> Candidate {
        let template = &source.expected;
        let rect = self.rect;
        let energy = self.frame.edge_integral.variance_sum(
            rect.x as usize,
            rect.y as usize,
            rect.width as usize,
            rect.height as usize,
        );
        if energy <= f32::EPSILON {
            return Candidate::missing(expected, template.size);
        }

        let step = coarse_step(template.size);
        let coarse = self.coarse_position(&template.edge, step);
        let first = self.refine(template, coarse, step as i32 + 2);
        let best = self.fit_size(&source.image, first);
        if self.is_match(best) {
            return best;
        }

        // Nearby text can win on edges, so require a gray match before refitting here.
        let nearby = self.refine(template, expected, 8);
        if nearby.gray_score >= self.gray_floor && self.rank(nearby) > self.rank(best) {
            self.fit_size(&source.image, nearby)
        } else {
            best
        }
    }

    fn coarse_position(&mut self, edge: &PreparedPlane, step: usize) -> Point {
        let frame = self.frame;
        let max_x = self.rect.right() - edge.width as i32;
        let max_y = self.rect.bottom() - edge.height as i32;
        let mut best_point = Point {
            x: self.rect.x,
            y: self.rect.y,
        };
        let mut best_score = -1.0;

        let grid = SearchGrid::new(&frame.edge, edge, self.rect, step);
        let columns = positions(self.rect.x, max_x, step);
        let mut sums = vec![0.0; (max_x - self.rect.x) as usize / step + 1];
        let mut energies = Vec::with_capacity(columns.len());

        'rows: for y in positions(self.rect.y, max_y, step) {
            self.candidate_count += columns.len() as u64;
            energies.clear();
            energies.extend(columns.iter().map(|&x| {
                frame
                    .edge_integral
                    .variance_sum(x as usize, y as usize, edge.width, edge.height)
            }));
            if edge.energy <= f32::EPSILON || energies.iter().all(|v| *v <= f32::EPSILON) {
                continue;
            }
            grid.numerators((y - self.rect.y) as usize, &mut sums);
            for (index, (&x, &energy)) in columns.iter().zip(&energies).enumerate() {
                if energy <= f32::EPSILON {
                    continue;
                }
                let score = if let Some(&sum) = sums.get(index) {
                    edge.normalize(sum, energy)
                } else {
                    // The right edge is always searched, even when it is off the grid.
                    normalized_cross_correlation_prepared(
                        &frame.edge,
                        &frame.edge_integral,
                        edge,
                        x as usize,
                        y as usize,
                    )
                };
                if score > best_score {
                    best_score = score;
                    best_point = Point { x, y };
                    if best_score >= 0.80 {
                        break 'rows;
                    }
                }
            }
        }
        best_point
    }

    /// Fits width and height separately because game updates can stretch an icon on one axis.
    fn fit_size(&mut self, image: &RgbaImage, located: Candidate) -> Candidate {
        if self.is_match(located) {
            return located;
        }
        let expected = located.size;
        let step = |length: u32| (length / 32).max(1) as i32;
        let (step_x, step_y) = (step(expected.width), step(expected.height));
        let mut best = located;
        loop {
            let previous = best.size;
            for (dx, dy) in [(-step_x, 0), (step_x, 0), (0, -step_y), (0, step_y)] {
                let size = Size {
                    width: best.size.width.saturating_add_signed(dx),
                    height: best.size.height.saturating_add_signed(dy),
                };
                if size.width.abs_diff(expected.width) > expected.width / 8
                    || size.height.abs_diff(expected.height) > expected.height / 8
                    || size.width > self.rect.width
                    || size.height > self.rect.height
                {
                    continue;
                }
                let around = Point {
                    x: best.point.x + (best.size.width as i32 - size.width as i32) / 2,
                    y: best.point.y + (best.size.height as i32 - size.height as i32) / 2,
                };
                let radius = coarse_step(size) as i32;
                let candidate = self.refine(&SizedTemplate::new(image, size), around, radius);
                if self.rank(candidate) > self.rank(best) {
                    best = candidate;
                }
            }
            if best.size == previous {
                return best;
            }
        }
    }

    fn refine(&mut self, template: &SizedTemplate, around: Point, radius: i32) -> Candidate {
        let frame = self.frame;
        let Size { width, height } = template.size;
        let max_x = self.rect.right() - width as i32;
        let max_y = self.rect.bottom() - height as i32;
        let left = (around.x - radius).clamp(self.rect.x, max_x);
        let top = (around.y - radius).clamp(self.rect.y, max_y);
        let right = (around.x + radius).clamp(left, max_x);
        let bottom = (around.y + radius).clamp(top, max_y);
        let area = Rect {
            x: left,
            y: top,
            width: (right - left) as u32 + width,
            height: (bottom - top) as u32 + height,
        };
        let edges = SearchGrid::new(&frame.edge, &template.edge, area, 1);
        let grays = SearchGrid::new(&frame.gray, &template.gray, area, 1);
        let mut edge_row = vec![0.0; (right - left + 1) as usize];
        let mut gray_row = vec![0.0; edge_row.len()];
        let mut best = Candidate::missing(Point { x: left, y: top }, template.size);
        for y in top..=bottom {
            edges.numerators((y - top) as usize, &mut edge_row);
            grays.numerators((y - top) as usize, &mut gray_row);
            for (x, (&edge, &gray)) in (left..).zip(edge_row.iter().zip(&gray_row)) {
                self.candidate_count += 1;
                let normalize = |numerator: f32,
                                 integral: &IntegralPlane,
                                 plane: &PreparedPlane| {
                    let energy =
                        integral.variance_sum(x as usize, y as usize, plane.width, plane.height);
                    plane.normalize(numerator, energy)
                };
                let candidate = Candidate {
                    point: Point { x, y },
                    size: template.size,
                    edge_score: normalize(edge, &frame.edge_integral, &template.edge),
                    gray_score: normalize(gray, &frame.gray_integral, &template.gray),
                };
                if self.rank(candidate) > self.rank(best) {
                    best = candidate;
                }
            }
        }
        best
    }
}

fn coarse_step(size: Size) -> usize {
    (size.width.min(size.height) as usize / 20).clamp(1, 6)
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

#[cfg(test)]
mod tests;
