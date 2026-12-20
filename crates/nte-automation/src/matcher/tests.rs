use image::{Rgba, RgbaImage};

use super::*;
use crate::profile::AutomationProfile;

#[test]
fn matcher_finds_offset_template() {
    let profile = AutomationProfile::default();
    let spec = &profile.templates["homeBoardFileIcon"];
    let template = load_template_image(spec).unwrap();
    let mut screen = RgbaImage::from_pixel(1920, 1080, Rgba([24, 28, 30, 255]));
    image::imageops::overlay(&mut screen, &template, 438, 982);
    let matcher = ImageTemplateMatcher::new(profile.templates);
    let matched = matcher.find("homeBoardFileIcon", &screen).unwrap();
    assert!(matched.matched);
    assert_eq!(matched.point, Point { x: 438, y: 982 });
}

#[test]
fn matcher_finds_template_in_cropped_search_rect_with_absolute_point() {
    let profile = AutomationProfile::default();
    let spec = &profile.templates["homeBoardFileIcon"];
    let template = load_template_image(spec).unwrap();
    let search_rect = spec.rect.expand(spec.search_padding).clamp(Size {
        width: 1920,
        height: 1080,
    });
    let expected = Point { x: 438, y: 982 };
    let mut crop = RgbaImage::from_pixel(
        search_rect.width,
        search_rect.height,
        Rgba([24, 28, 30, 255]),
    );
    image::imageops::overlay(
        &mut crop,
        &template,
        i64::from(expected.x - search_rect.x),
        i64::from(expected.y - search_rect.y),
    );
    let matcher = ImageTemplateMatcher::new(profile.templates);

    let matched = matcher
        .find_in_rect("homeBoardFileIcon", &crop, search_rect)
        .unwrap();

    assert!(matched.matched);
    assert_eq!(matched.point, expected);
    assert_eq!(matched.searched_rect, search_rect);

    let dib: Vec<_> = crop
        .pixels()
        .map(|&Rgba([r, g, b, _])| [b, g, r, 0])
        .collect();
    let frame = MatchFrame::from_bgra(&dib, search_rect, search_rect);
    let direct = matcher
        .verify_in_frame("homeBoardFileIcon", &frame, search_rect)
        .unwrap();
    assert_eq!(direct.point, matched.point);
    assert_eq!(direct.edge_score, matched.edge_score);
    assert_eq!(direct.gray_score, matched.gray_score);
}

#[test]
fn matcher_observation_distinguishes_missing_template() {
    let profile = AutomationProfile::default();
    let spec = &profile.templates["homeBoardFileIcon"];
    let search_rect = spec.rect.expand(spec.search_padding).clamp(Size {
        width: 1920,
        height: 1080,
    });
    let crop = RgbaImage::from_pixel(
        search_rect.width,
        search_rect.height,
        Rgba([24, 28, 30, 255]),
    );
    let matcher = ImageTemplateMatcher::new(profile.templates);

    let observed = matcher
        .observe_in_rect("homeBoardFileIcon", &crop, search_rect)
        .unwrap();

    assert!(observed.is_none());
}

#[test]
fn matcher_observation_keeps_invalid_search_as_error() {
    let profile = AutomationProfile::default();
    let matcher = ImageTemplateMatcher::new(profile.templates);
    let crop = RgbaImage::from_pixel(1, 1, Rgba([24, 28, 30, 255]));
    let search_rect = Rect {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
    };

    let error = matcher
        .observe_in_rect("homeBoardFileIcon", &crop, search_rect)
        .unwrap_err();

    assert!(
        error
            .to_string()
            .contains("template search area is smaller than template")
    );
}

#[test]
fn matcher_finds_v13_fork_activity_in_bounded_search_rect() {
    let profile = AutomationProfile::default();
    let matcher = ImageTemplateMatcher::new(profile.templates);
    let client_size = Size {
        width: 1920,
        height: 1080,
    };
    let search_rect = matcher
        .search_rect("forkActivityTimeIcon", client_size)
        .unwrap();
    let crop = image::load_from_memory(include_bytes!(
        "../../tests/fixtures/templates/fork_activity_v13.png"
    ))
    .unwrap()
    .to_rgba8();

    let matched = matcher
        .find_in_rect("forkActivityTimeIcon", &crop, search_rect)
        .unwrap();

    assert_eq!(
        search_rect,
        Rect {
            x: 326,
            y: 410,
            width: 186,
            height: 188,
        }
    );
    assert_eq!(matched.searched_rect, search_rect);
    assert_eq!(matched.point, Point { x: 406, y: 490 });
    assert_eq!(
        matched.size,
        Size {
            width: 26,
            height: 28
        }
    );
    assert_eq!(
        Point {
            x: matched.point.x + matched.size.width as i32 / 2,
            y: matched.point.y + matched.size.height as i32 / 2,
        },
        Point { x: 419, y: 504 }
    );
}

#[test]
fn matcher_finds_scaled_4k_template_from_1080_asset() {
    let profile = AutomationProfile::default();
    let base_spec = &profile.templates["recordTabSelectedCap"];
    let original = load_template_image(base_spec).unwrap();
    let scaled = profile
        .scaled(Size {
            width: 3840,
            height: 2160,
        })
        .unwrap();
    let spec = &scaled.templates["recordTabSelectedCap"];
    let template = resize_template(&original, spec.rect.size());
    let expected_point = Point {
        x: spec.rect.x + 4,
        y: spec.rect.y - 3,
    };
    let mut screen = RgbaImage::from_pixel(3840, 2160, Rgba([8, 12, 16, 255]));
    image::imageops::overlay(
        &mut screen,
        template.as_ref(),
        i64::from(expected_point.x),
        i64::from(expected_point.y),
    );
    let matcher = ImageTemplateMatcher::new(scaled.templates);
    let matched = matcher.find("recordTabSelectedCap", &screen).unwrap();
    assert!(matched.matched);
    assert!((matched.point.x - expected_point.x).abs() <= 6);
    assert!((matched.point.y - expected_point.y).abs() <= 6);
}
