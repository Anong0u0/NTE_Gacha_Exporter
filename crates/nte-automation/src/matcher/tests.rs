use image::{Rgba, RgbaImage};

use super::*;
use crate::profile::AutomationProfile;

fn center(found: &TemplateMatch) -> Point {
    Point {
        x: found.point.x + found.size.width as i32 / 2,
        y: found.point.y + found.size.height as i32 / 2,
    }
}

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
    let found = matcher
        .best_in_rect("homeBoardFileIcon", &crop, search_rect)
        .unwrap();
    assert_eq!(found.candidate_count, 0);
}

#[test]
fn matcher_keeps_a_valid_dim_icon_when_a_stronger_edge_fails_the_gray_floor() {
    let profile = AutomationProfile::default();
    let name = "homeForkEntryIcon";
    let spec = &profile.templates[name];
    let search = spec.rect.expand(spec.search_padding);
    let expected = spec.rect.center();
    let original = load_template_image(spec).unwrap();
    let mut icon = nte_image::resize(&original, 70, 66, nte_image::Filter::Triangle).into_owned();
    let (width, height) = icon.dimensions();
    for (x, y, pixel) in icon.enumerate_pixels_mut() {
        let light = 130 - (x + y) * 104 / (width + height);
        for channel in &mut pixel.0[..3] {
            *channel = (u32::from(*channel) * 16 / 100 + light) as u8;
        }
    }
    let mut crop = RgbaImage::from_fn(search.width, search.height, |x, y| {
        let v = (((x + search.x as u32) * 19 + (y + search.y as u32) * 3) % 23 + 41) as u8;
        Rgba([v, v, v, 255])
    });
    image::imageops::overlay(
        &mut crop,
        &icon,
        i64::from((search.width - width) / 2),
        i64::from((search.height - height) / 2),
    );
    let matcher = ImageTemplateMatcher::new(profile.templates);
    let found = matcher.find_in_rect(name, &crop, search).unwrap();
    assert_eq!(center(&found), expected);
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

fn fork_activity_crop() -> RgbaImage {
    nte_image::decode_png(include_bytes!(
        "../../tests/fixtures/templates/fork_activity_v13.png"
    ))
    .unwrap()
}

#[test]
fn matcher_finds_scaled_clock_when_coarse_search_locks_onto_nearby_text() {
    let size = Size {
        width: 1280,
        height: 720,
    };
    let profile = AutomationProfile::default().scaled(size).unwrap();
    let name = "forkActivityTimeIcon";
    let matcher = ImageTemplateMatcher::new(profile.templates);
    let search = matcher.search_rect(name, size).unwrap();
    let page = fork_activity_crop();
    let scaled = nte_image::resize(&page, 136, 137, nte_image::Filter::Triangle);
    let local = Rect {
        x: 0,
        y: 0,
        ..search
    };
    for (search, offset) in [(search, 0), (search, 6), (search, 12), (local, 6)] {
        let crop =
            image::imageops::crop_imm(scaled.as_ref(), offset, offset, search.width, search.height)
                .to_image();
        let found = matcher.find_in_rect(name, &crop, search).unwrap();
        let expected = Point {
            x: search.x + (scaled.width() / 2 - offset) as i32,
            y: search.y + (scaled.height() / 2 - offset) as i32,
        };
        assert_eq!(center(&found), expected);
    }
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
    let crop = fork_activity_crop();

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
    assert_eq!(center(&matched), Point { x: 419, y: 504 });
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
    let template = nte_image::resize(
        &original,
        spec.rect.width,
        spec.rect.height,
        nte_image::Filter::Triangle,
    );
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

#[test]
fn matcher_fits_width_and_height_separately() {
    let client_size = Size {
        width: 2560,
        height: 1440,
    };
    let profile = AutomationProfile::default().scaled(client_size).unwrap();
    let matcher = ImageTemplateMatcher::new(profile.templates);
    let page = image::load_from_memory(include_bytes!(
        "../../tests/fixtures/templates/fork_detail.png"
    ))
    .unwrap()
    .to_rgba8();
    let origin = Point { x: 2176, y: 275 };
    let icon_center = (144.0, 117.0);

    for (stretch_x, stretch_y) in [(1.0, 1.0), (1.0, 0.9), (1.0, 1.1), (0.9, 1.0), (1.1, 1.0)] {
        let screen_rect = Rect {
            x: origin.x,
            y: origin.y,
            width: (page.width() as f32 * stretch_x) as u32,
            height: (page.height() as f32 * stretch_y) as u32,
        };
        let stretched = nte_image::resize(
            &page,
            screen_rect.width,
            screen_rect.height,
            nte_image::Filter::Triangle,
        );

        let matched = matcher
            .find_in_rect("forkDetailFileIcon", &stretched, screen_rect)
            .unwrap();

        let center = center(&matched);
        assert!(
            ((center.x - origin.x) as f32 - icon_center.0 * stretch_x).abs() <= 3.0,
            "{matched:?}"
        );
        assert!(
            ((center.y - origin.y) as f32 - icon_center.1 * stretch_y).abs() <= 3.0,
            "{matched:?}"
        );
    }
}
