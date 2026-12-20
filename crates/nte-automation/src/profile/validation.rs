const PROFILE_SCHEMA: &str = "nte-gacha-auto-profile";
const PROFILE_SCHEMA_VERSION: u32 = 4;
const SUPPORTED_ASPECT_RATIO: &str = "16:9";

fn validate_profile(profile: &AutomationProfile) -> Result<(), String> {
    let mut errors = Vec::new();
    if profile.schema != PROFILE_SCHEMA {
        errors.push(format!("schema must be {PROFILE_SCHEMA}"));
    }
    if profile.schema_version != PROFILE_SCHEMA_VERSION {
        errors.push(format!("schemaVersion must be {PROFILE_SCHEMA_VERSION}"));
    }
    if profile.aspect_ratio != SUPPORTED_ASPECT_RATIO {
        errors.push(format!("aspectRatio must be {SUPPORTED_ASPECT_RATIO}"));
    }
    if !is_supported_client_size(profile.base_client_size) {
        errors.push("baseClientSize must be 16:9".to_string());
    }
    for (name, point) in &profile.points {
        validate_point(
            *point,
            profile.base_client_size,
            &format!("points.{name}"),
            &mut errors,
        );
    }
    for (name, rect) in &profile.rects {
        validate_rect(
            *rect,
            profile.base_client_size,
            &format!("rects.{name}"),
            &mut errors,
        );
    }
    for (name, template) in &profile.templates {
        validate_rect(
            template.rect,
            profile.base_client_size,
            &format!("templates.{name}.rect"),
            &mut errors,
        );
        validate_point(
            template.search_padding,
            profile.base_client_size,
            &format!("templates.{name}.searchPadding"),
            &mut errors,
        );
        if template_bytes(template.file).is_none() {
            errors.push(format!("template not bundled: {}", template.file));
        }
    }
    for (index, step) in profile.workflow.iter().enumerate() {
        validate_workflow_step(index, step, profile, &mut errors);
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn validate_workflow_step(
    index: usize,
    step: &WorkflowStep,
    profile: &AutomationProfile,
    errors: &mut Vec<String>,
) {
    let prefix = format!("workflow[{index}]");
    match step.action {
        "verifyTemplate" => validate_ref(
            step.template,
            &profile.templates,
            "template",
            &prefix,
            errors,
        ),
        "click" => validate_ref(step.point, &profile.points, "point", &prefix, errors),
        "clickTemplate" => {
            validate_ref(
                step.template,
                &profile.templates,
                "template",
                &prefix,
                errors,
            );
            validate_optional_ref(
                step.target_template,
                &profile.templates,
                "targetTemplate",
                &prefix,
                errors,
            );
            reject_point_override(step, &prefix, errors);
        }
        "clickUntilTemplate" => {
            validate_ref(
                step.template,
                &profile.templates,
                "template",
                &prefix,
                errors,
            );
            if step.point_sequence.is_empty() {
                errors.push(format!("{prefix}.pointSequence is required"));
            }
            for point in &step.point_sequence {
                if !profile.points.contains_key(point) {
                    errors.push(format!(
                        "{prefix}.pointSequence references missing point {point}"
                    ));
                }
            }
        }
        "clickTemplateUntilTemplate" => {
            validate_ref(
                step.template,
                &profile.templates,
                "template",
                &prefix,
                errors,
            );
            validate_ref(
                step.target_template,
                &profile.templates,
                "targetTemplate",
                &prefix,
                errors,
            );
            reject_point_override(step, &prefix, errors);
        }
        "pressEsc" => {}
        "page" => {
            validate_ref(step.page_rect, &profile.rects, "pageRect", &prefix, errors);
            validate_ref(
                step.next_button,
                &profile.points,
                "nextButton",
                &prefix,
                errors,
            );
            if step.pool.unwrap_or_default().is_empty() {
                errors.push(format!("{prefix}.pool is required"));
            }
        }
        other => errors.push(format!("{prefix}.action is unsupported: {other}")),
    }
    if step.settle.is_some_and(|value| value < 0.0) {
        errors.push(format!("{prefix}.settle must be non-negative"));
    }
    if step.first_click_settle.is_some_and(|value| value < 0.0) {
        errors.push(format!("{prefix}.firstClickSettle must be non-negative"));
    }
}

fn reject_point_override(step: &WorkflowStep, prefix: &str, errors: &mut Vec<String>) {
    if step.point.is_some() {
        errors.push(format!(
            "{prefix}.point is not allowed for template click actions"
        ));
    }
}

fn validate_ref<T>(
    value: Option<&str>,
    map: &BTreeMap<&str, T>,
    field: &str,
    prefix: &str,
    errors: &mut Vec<String>,
) {
    match value {
        Some(value) if map.contains_key(value) => {}
        Some(value) => errors.push(format!("{prefix}.{field} references missing id {value}")),
        None => errors.push(format!("{prefix}.{field} is required")),
    }
}

fn validate_optional_ref<T>(
    value: Option<&str>,
    map: &BTreeMap<&str, T>,
    field: &str,
    prefix: &str,
    errors: &mut Vec<String>,
) {
    if let Some(value) = value
        && !map.contains_key(value)
    {
        errors.push(format!("{prefix}.{field} references missing id {value}"));
    }
}

fn validate_point(point: Point, size: Size, field: &str, errors: &mut Vec<String>) {
    if point.x < 0 || point.y < 0 || point.x > size.width as i32 || point.y > size.height as i32 {
        errors.push(format!(
            "{field} outside client: {},{} for {}x{}",
            point.x, point.y, size.width, size.height
        ));
    }
}

fn validate_rect(rect: Rect, size: Size, field: &str, errors: &mut Vec<String>) {
    if rect.width == 0 || rect.height == 0 {
        errors.push(format!("{field} must be positive"));
    }
    if rect.x < 0
        || rect.y < 0
        || rect.right() > size.width as i32
        || rect.bottom() > size.height as i32
    {
        errors.push(format!(
            "{field} outside client: {},{} {}x{} for {}x{}",
            rect.x, rect.y, rect.width, rect.height, size.width, size.height
        ));
    }
}
