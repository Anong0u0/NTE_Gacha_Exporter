use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

const ASPECT_RATIO_TOLERANCE: f64 = 0.01;

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub struct WindowSpec {
    pub exe: &'static str,
    pub class_name: &'static str,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub struct TemplateSpec {
    pub file: &'static str,
    pub rect: Rect,
    pub search_padding: Point,
    #[serde(default)]
    pub threshold: f32,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub struct WorkflowStep {
    pub action: &'static str,
    pub status: &'static str,
    pub point: Option<&'static str>,
    #[serde(default)]
    pub point_sequence: Vec<&'static str>,
    pub template: Option<&'static str>,
    pub target_template: Option<&'static str>,
    pub page_rect: Option<&'static str>,
    pub next_button: Option<&'static str>,
    pub pool: Option<&'static str>,
    pub first_click_settle: Option<f64>,
    pub settle: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub struct AutomationProfile {
    pub schema: &'static str,
    pub schema_version: u32,
    pub profile: &'static str,
    pub base_client_size: Size,
    pub aspect_ratio: &'static str,
    pub window: WindowSpec,
    pub points: BTreeMap<&'static str, Point>,
    pub rects: BTreeMap<&'static str, Rect>,
    pub templates: BTreeMap<&'static str, TemplateSpec>,
    pub workflow: Vec<WorkflowStep>,
}

pub fn is_supported_client_size(size: Size) -> bool {
    if size.width == 0 || size.height == 0 {
        return false;
    }
    let ratio = size.width as f64 / size.height as f64;
    (ratio - 16.0 / 9.0).abs() <= ASPECT_RATIO_TOLERANCE
}

pub(crate) fn template_bytes(file: &str) -> Option<&'static [u8]> {
    match file {
        "templates/board_details_close_icon.png" => Some(include_bytes!(
            "../../assets/templates/board_details_close_icon.png"
        )),
        "templates/home_board_file_icon.png" => Some(include_bytes!(
            "../../assets/templates/home_board_file_icon.png"
        )),
        "templates/home_fork_entry_icon.png" => Some(include_bytes!(
            "../../assets/templates/home_fork_entry_icon.png"
        )),
        "templates/record_tab_selected_cap.png" => Some(include_bytes!(
            "../../assets/templates/record_tab_selected_cap.png"
        )),
        "templates/fork_shop_selected_icon.png" => Some(include_bytes!(
            "../../assets/templates/fork_shop_selected_icon.png"
        )),
        "templates/fork_activity_time_icon.png" => Some(include_bytes!(
            "../../assets/templates/fork_activity_time_icon.png"
        )),
        "templates/fork_detail_file_icon.png" => Some(include_bytes!(
            "../../assets/templates/fork_detail_file_icon.png"
        )),
        _ => None,
    }
}
