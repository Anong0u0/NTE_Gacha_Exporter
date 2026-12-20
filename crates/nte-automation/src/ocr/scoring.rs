fn scaled_len(value: u32, scale: f32) -> i32 {
    (value as f32 * scale).round().max(1.0) as i32
}

impl GlyphClassifier<'_> {
    fn score_field(
        &mut self,
        target: &TargetMask,
        components: &[TextComponent],
    ) -> Vec<FieldCandidate> {
        let mut by_value = HashMap::<u32, FieldCandidate>::new();
        for slots in slot_sequences(components, target.width, target.height, MAX_FIELD_DIGITS) {
            let slot_scores = slots
                .iter()
                .map(|slot| {
                    self.classify_glyph(target, *slot)
                        .iter()
                        .copied()
                        .filter(|candidate| candidate.ch.is_ascii_digit())
                        .collect::<GlyphScores>()
                })
                .collect::<Vec<_>>();
            if slot_scores.iter().any(Vec::is_empty) {
                continue;
            }
            for candidate in number_candidates(&slot_scores) {
                by_value
                    .entry(candidate.value)
                    .and_modify(|current| {
                        if candidate.score > current.score {
                            *current = candidate;
                        }
                    })
                    .or_insert(candidate);
            }
        }
        by_value.into_values().collect()
    }

    fn classify_glyph(&mut self, target: &TargetMask, slot: GlyphSlot) -> &[GlyphCandidate] {
        // Thresholds change segmentation, but the scores only depend on the original pixels.
        let absolute = GlyphSlot {
            left: target.left + slot.left,
            top: target.top + slot.top,
            ..slot
        };
        self.scores.entry(absolute).or_insert_with(|| {
            let templates = self.templates.entry(slot.height).or_insert_with(|| {
                self.reader
                    .templates
                    .iter()
                    .map(|template| {
                        let scale = slot.height as f32 / template.height.max(1) as f32;
                        scaled_template(template, scale)
                    })
                    .collect()
            });
            let mut scores = Vec::new();
            for (&ch, indices) in &self.reader.template_indices_by_char {
                let score = indices
                    .iter()
                    .map(|&index| score_template_slot(&templates[index], target, slot))
                    .fold(0.0_f32, f32::max);
                if score >= MIN_GLYPH_SCORE {
                    scores.push(GlyphCandidate { ch, score });
                }
            }
            scores.sort_by(|left, right| {
                right
                    .score
                    .total_cmp(&left.score)
                    .then_with(|| left.ch.cmp(&right.ch))
            });
            scores.truncate(5);
            scores
        })
    }
}

fn score_template_slot(template: &ScaledTemplate, target: &TargetMask, slot: GlyphSlot) -> f32 {
    let left = (slot.width as i32 - template.width as i32) / 2;
    let top = (slot.height as i32 - template.height as i32) / 2;
    let stride = template.width as usize + 2;
    let mut tp = [0.0; GLYPH_OFFSETS];
    let mut fp = [0.0; GLYPH_OFFSETS];
    let mut tn = [0.0; GLYPH_OFFSETS];
    let mut miss = [0.0; GLYPH_OFFSETS];
    for y in 0..slot.height {
        let row = ((slot.top + y) * target.width + slot.left) as usize;
        let weights = &target.weights[row..row + slot.width as usize];
        let source_y = (y as i32 + 1 - top) as usize;
        let masks = &template.masks[source_y * stride..(source_y + 1) * stride];
        for (x, &weight) in weights.iter().enumerate() {
            let source_x = (x as i32 + 1 - left) as usize;
            let mask = masks.get(source_x).copied().unwrap_or(0);
            let inverse = 1.0 - weight;
            for i in 0..GLYPH_OFFSETS {
                let on = mask & (1 << i) != 0;
                tp[i] += if on { weight } else { 0.0 };
                fp[i] += if on { inverse } else { 0.0 };
                miss[i] += if on { 0.0 } else { weight };
                tn[i] += if on { 0.0 } else { inverse };
            }
        }
    }
    let width_fit = 1.0
        - ((slot.width as f32 - template.width as f32).abs()
            / slot.width.max(template.width) as f32)
            .clamp(0.0, 1.0);
    (0..GLYPH_OFFSETS)
        .map(|i| glyph_score(tp[i], fp[i], miss[i], tn[i], width_fit))
        .fold(0.0, f32::max)
}

fn glyph_score(
    true_positive: f32,
    false_positive: f32,
    false_negative: f32,
    true_negative: f32,
    width_fit: f32,
) -> f32 {
    let rendered_mass = true_positive + false_positive;
    let target_mass = true_positive + false_negative;
    if rendered_mass == 0.0 || target_mass == 0.0 {
        return 0.0;
    }
    let dice = (2.0 * true_positive) / (rendered_mass + target_mass);
    let recall = true_positive / target_mass;
    let specificity_denominator = true_negative + false_positive;
    let specificity = if specificity_denominator == 0.0 {
        1.0
    } else {
        true_negative / specificity_denominator
    };
    dice * 0.58 + recall * 0.22 + specificity * 0.10 + width_fit * 0.10
}

fn scaled_template(template: &GlyphTemplate, scale: f32) -> ScaledTemplate {
    let width = scaled_len(template.width, scale).max(1) as u32;
    let height = scaled_len(template.height, scale).max(1) as u32;
    // One bit for each translation in the 3×3 neighborhood, with a one-pixel border.
    let stride = width + 2;
    let mut masks = vec![0; (stride * (height + 2)) as usize];
    for y in 0..height {
        for x in 0..width {
            if sample_mask(
                template.width,
                template.height,
                width,
                height,
                x,
                y,
                |sx, sy| template.get(sx, sy),
            ) {
                for dy in 0..3 {
                    for dx in 0..3 {
                        masks[((y + dy) * stride + x + dx) as usize] |= 1 << (dy * 3 + dx);
                    }
                }
            }
        }
    }
    ScaledTemplate {
        width,
        height,
        masks,
    }
}

fn sample_mask(
    mask_width: u32,
    mask_height: u32,
    width: u32,
    height: u32,
    x: u32,
    y: u32,
    get: impl Fn(u32, u32) -> bool,
) -> bool {
    if x >= width || y >= height {
        return false;
    }
    let sx = scaled_index(x, width, mask_width);
    let sy = scaled_index(y, height, mask_height);
    get(sx, sy)
}

fn scaled_index(value: u32, source: u32, target: u32) -> u32 {
    if source <= 1 || target <= 1 {
        return 0;
    }
    ((value as u64 * (target - 1) as u64) / (source - 1) as u64) as u32
}

fn load_digit_templates() -> Vec<GlyphTemplate> {
    DIGIT_TEMPLATE_BYTES
        .iter()
        .map(|(ch, bytes)| {
            let image = nte_image::decode_png(bytes)
                .expect("bundled page digit template must decode");
            let (left, top, right, bottom) = template_alpha_bounds(&image)
                .expect("bundled page digit template must contain alpha mask");
            let width = right - left + 1;
            let height = bottom - top + 1;
            let mut data = Vec::with_capacity((width * height) as usize);
            for y in top..=bottom {
                for x in left..=right {
                    data.push(image.get_pixel(x, y)[3] >= 128);
                }
            }
            GlyphTemplate {
                ch: *ch,
                width,
                height,
                data,
            }
        })
        .collect()
}

fn template_alpha_bounds(image: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let mut min_x = image.width();
    let mut min_y = image.height();
    let mut max_x = 0_u32;
    let mut max_y = 0_u32;
    let mut found = false;

    for y in 0..image.height() {
        for x in 0..image.width() {
            if image.get_pixel(x, y)[3] < 128 {
                continue;
            }
            found = true;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }

    found.then_some((min_x, min_y, max_x, max_y))
}

fn index_templates_by_char(templates: &[GlyphTemplate]) -> HashMap<char, Vec<usize>> {
    let mut indices = HashMap::<char, Vec<usize>>::new();
    for (index, template) in templates.iter().enumerate() {
        indices.entry(template.ch).or_default().push(index);
    }
    indices
}
