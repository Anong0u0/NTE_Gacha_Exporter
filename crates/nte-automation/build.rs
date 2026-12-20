#[path = "src/model/geometry.rs"]
pub mod geometry;
use geometry::{Point, Rect, Size};

include!("src/profile/spec.rs");
include!("src/profile/validation.rs");

fn main() {
    println!("cargo:rerun-if-changed=assets/default.json");
    let profile: AutomationProfile =
        serde_json::from_str(include_str!("assets/default.json")).unwrap();
    validate_profile(&profile).unwrap();
    uneval::to_out_dir(profile, "default.rs").unwrap();
}
