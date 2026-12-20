use crate::error::{AutomationError, AutomationResult};
use crate::model::{Point, Rect, Size};

include!("profile/spec.rs");
#[cfg(test)]
include!("profile/validation.rs");

impl TemplateSpec {
    pub fn edge_threshold(&self, name: &str) -> f32 {
        match name {
            "recordTabSelectedCap" => 0.50,
            "forkActivityTimeIcon" => 0.48,
            "forkDetailFileIcon" => 0.62,
            _ => 0.56,
        }
    }

    pub fn gray_floor(&self, name: &str) -> f32 {
        match name {
            "recordTabSelectedCap" => 0.20,
            "forkActivityTimeIcon" => 0.25,
            _ => 0.32,
        }
    }
}

impl Default for AutomationProfile {
    #[expect(
        clippy::useless_conversion,
        reason = "uneval emits .into() for both borrowed and owned strings"
    )]
    fn default() -> Self {
        include!(concat!(env!("OUT_DIR"), "/default.rs"))
    }
}

impl AutomationProfile {
    pub fn scaled(mut self, client_size: Size) -> AutomationResult<Self> {
        ensure_supported_client_size(client_size)?;
        let scale_x = client_size.width as f64 / self.base_client_size.width as f64;
        let scale_y = client_size.height as f64 / self.base_client_size.height as f64;
        for point in self.points.values_mut() {
            *point = scale_point(*point, scale_x, scale_y);
        }
        for rect in self.rects.values_mut() {
            *rect = scale_rect(*rect, scale_x, scale_y);
        }
        for template in self.templates.values_mut() {
            template.rect = scale_rect(template.rect, scale_x, scale_y);
            template.search_padding = scale_point(template.search_padding, scale_x, scale_y);
        }
        self.base_client_size = client_size;
        Ok(self)
    }
}

pub fn ensure_supported_client_size(size: Size) -> AutomationResult<()> {
    if is_supported_client_size(size) {
        Ok(())
    } else {
        Err(AutomationError::message(format!(
            "auto page supports 16:9 game client only, got {}x{}",
            size.width, size.height
        )))
    }
}

fn scale_point(point: Point, scale_x: f64, scale_y: f64) -> Point {
    Point {
        x: (point.x as f64 * scale_x).round() as i32,
        y: (point.y as f64 * scale_y).round() as i32,
    }
}

fn scale_rect(rect: Rect, scale_x: f64, scale_y: f64) -> Rect {
    Rect {
        x: (rect.x as f64 * scale_x).round() as i32,
        y: (rect.y as f64 * scale_y).round() as i32,
        width: ((rect.width as f64 * scale_x).round() as u32).max(1),
        height: ((rect.height as f64 * scale_y).round() as u32).max(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_profile_matches_source() {
        let expected: AutomationProfile =
            serde_json::from_str(include_str!("../assets/default.json")).unwrap();
        assert_eq!(AutomationProfile::default(), expected);
    }

    #[test]
    fn profile_loads_and_scales_16_9_sizes() {
        let profile = AutomationProfile::default();
        assert_eq!(profile.schema_version, 4);
        assert_eq!(profile.base_client_size.width, 1920);
        let scaled = profile
            .scaled(Size {
                width: 3840,
                height: 2160,
            })
            .unwrap();
        assert_eq!(scaled.points["boardRecordTab"].x, 2690);
        assert_eq!(scaled.rects["boardPageNumber"].width, 280);
        assert!(scaled.templates["recordTabSelectedCap"].rect.width >= 176);
    }

    #[test]
    fn profile_rejects_click_template_without_template() {
        let mut profile = AutomationProfile::default();
        let step = profile
            .workflow
            .iter_mut()
            .find(|step| step.action == "clickTemplate")
            .unwrap();
        step.template = None;

        let error = validate_profile(&profile).unwrap_err();

        assert!(error.contains(".template is required"));
    }

    #[test]
    fn profile_rejects_template_click_point_override() {
        for action in ["clickTemplate", "clickTemplateUntilTemplate"] {
            let mut profile = AutomationProfile::default();
            let step = profile
                .workflow
                .iter_mut()
                .find(|step| step.action == action)
                .unwrap();
            step.point = Some("boardRecordTab");

            let error = validate_profile(&profile).unwrap_err();

            assert!(error.contains(".point is not allowed for template click actions"));
        }
    }

    #[test]
    fn profile_rejects_negative_template_first_click_settle() {
        let mut profile = AutomationProfile::default();
        let step = profile
            .workflow
            .iter_mut()
            .find(|step| step.action == "clickTemplate")
            .unwrap();
        step.first_click_settle = Some(-0.1);

        let error = validate_profile(&profile).unwrap_err();

        assert!(error.contains(".firstClickSettle must be non-negative"));
    }

    #[test]
    fn profile_rejects_missing_optional_click_template_target() {
        let mut profile = AutomationProfile::default();
        let step = profile
            .workflow
            .iter_mut()
            .find(|step| step.action == "clickTemplate")
            .unwrap();
        step.target_template = Some("missingTarget");

        let error = validate_profile(&profile).unwrap_err();

        assert!(error.contains(".targetTemplate references missing id missingTarget"));
    }

    #[test]
    fn board_record_tab_is_clicked_before_verifying_its_selection() {
        let profile = AutomationProfile::default();
        let [details, tab, verify, ..] = profile.workflow.as_slice() else {
            panic!("expected board navigation steps");
        };
        assert_eq!(details.template, Some("homeBoardFileIcon"));
        assert_eq!(details.target_template, Some("boardDetailsCloseIcon"));
        assert_eq!(tab.point, Some("boardRecordTab"));
        assert_eq!(verify.action, "verifyTemplate");
        assert_eq!(verify.template, Some("recordTabSelectedCap"));
    }

    #[test]
    fn only_board_details_defines_first_click_settle() {
        let profile = AutomationProfile::default();

        for step in profile
            .workflow
            .iter()
            .filter(|step| matches!(step.action, "clickTemplate" | "clickTemplateUntilTemplate"))
        {
            let expected = (step.status == "boardDetails").then_some(0.5);
            assert_eq!(step.first_click_settle, expected, "{}", step.status);
        }
    }

    #[test]
    fn profile_has_no_fixed_points_for_template_backed_clicks() {
        let profile = AutomationProfile::default();
        for removed in [
            "homeBoardFile",
            "homeForkEntry",
            "forkActivityCard",
            "forkDetailFile",
        ] {
            assert!(!profile.points.contains_key(removed));
            assert!(profile.workflow.iter().all(|step| {
                step.point != Some(removed) && !step.point_sequence.contains(&removed)
            }));
        }
    }

    #[test]
    fn profile_rejects_non_16_9_sizes() {
        let profile = AutomationProfile::default();
        let error = profile
            .scaled(Size {
                width: 1920,
                height: 1200,
            })
            .unwrap_err();
        assert!(error.to_string().contains("16:9"));
    }
}
