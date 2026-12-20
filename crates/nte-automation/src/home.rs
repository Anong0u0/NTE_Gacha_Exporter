use std::thread;
use std::time::Duration;

use crate::error::AutomationResult;
use crate::matcher::{ImageTemplateMatcher, MatchFrame};
use crate::model::Rect;
use crate::profile::AutomationProfile;
use crate::screenshot::WindowCaptureClient;
use crate::window;

const BOARD: &str = "homeBoardFileIcon";
const FORK: &str = "homeForkEntryIcon";
const RESTORE_HOME_ATTEMPTS: usize = 10;
const RESTORE_HOME_INTERVAL: Duration = Duration::from_millis(400);

pub fn restore_game_home(pid: u32) -> AutomationResult<()> {
    let base_profile = AutomationProfile::default();
    let mut game_window = window::resolve_game_window(pid, base_profile.window.class_name)?;
    let profile = base_profile.scaled(game_window.client_size())?;
    let mut capture = WindowCaptureClient::new(game_window.hwnd);
    let matcher = ImageTemplateMatcher::new(profile.templates);

    let mut attempts = 0;
    loop {
        game_window = window::refresh_window(&game_window)?;
        window::force_foreground(&game_window)?;
        let size = game_window.client_size();
        let board = matcher.search_rect(BOARD, size)?;
        let fork = matcher.search_rect(FORK, size)?;
        let search = home_search(board, fork);
        let result = {
            let bounds = MatchFrame::bounds(search, size);
            let frame = MatchFrame::from_bgra(capture.capture_bgra(bounds)?, bounds, search);
            matcher
                .verify_in_frame(BOARD, &frame, board)
                .and_then(|_| matcher.verify_in_frame(FORK, &frame, fork))
        };
        if result.is_ok() || attempts == RESTORE_HOME_ATTEMPTS {
            return result.map(|_| ());
        }
        window::foreground_escape(&game_window)?;
        thread::sleep(RESTORE_HOME_INTERVAL);
        attempts += 1;
    }
}

fn home_search(board: Rect, fork: Rect) -> Rect {
    let x = board.x.min(fork.x);
    let y = board.y.min(fork.y);
    Rect {
        x,
        y,
        width: (board.right().max(fork.right()) - x) as u32,
        height: (board.bottom().max(fork.bottom()) - y) as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Point, Size};
    use crate::profile::{TemplateSpec, template_bytes};
    use image::{Rgba, RgbaImage, imageops};

    fn home_icon(spec: &TemplateSpec) -> RgbaImage {
        let template = nte_image::decode_png(template_bytes(spec.file).unwrap()).unwrap();
        imageops::resize(
            &template,
            spec.rect.width,
            spec.rect.height,
            imageops::FilterType::Triangle,
        )
    }

    #[test]
    fn low_contrast_home_icon_stays_above_the_gray_threshold() {
        let size = Size {
            width: 1280,
            height: 720,
        };
        let profile = AutomationProfile::default().scaled(size).unwrap();
        let spec = &profile.templates[BOARD];
        let mut icon = home_icon(spec);
        let (width, height) = icon.dimensions();
        // A dim, backlit icon whose full-frame gray correlation is just over 0.32.
        for (x, y, pixel) in icon.enumerate_pixels_mut() {
            let light = 125 - (x + y) * 107 / (width + height) + u32::from(y * width + x < 42);
            for channel in &mut pixel.0[..3] {
                *channel = (u32::from(*channel) * 16 / 100 + light) as u8;
            }
        }
        let matcher = ImageTemplateMatcher::new(profile.templates.clone());
        let board = matcher.search_rect(BOARD, size).unwrap();
        let fork = matcher.search_rect(FORK, size).unwrap();
        let frame = MatchFrame::bounds(home_search(board, fork), size);
        let mut image = RgbaImage::from_fn(frame.width, frame.height, |x, y| {
            let light = (((x + frame.x as u32) * 19 + (y + frame.y as u32) * 3) % 23 + 41) as u8;
            Rgba([light, light, light, 255])
        });
        let fork_spec = &profile.templates[FORK];
        let fork_icon = home_icon(fork_spec);
        for (icon, rect) in [(&icon, spec.rect), (&fork_icon, fork_spec.rect)] {
            imageops::overlay(
                &mut image,
                icon,
                i64::from(rect.x + 2 - frame.x),
                i64::from(rect.y + 2 - frame.y),
            );
        }
        let dib: Vec<_> = image
            .pixels()
            .map(|&Rgba([r, g, b, _])| [b, g, r, 0])
            .collect();
        let prepared = MatchFrame::from_bgra(&dib, frame, home_search(board, fork));
        let found = matcher.verify_in_frame(BOARD, &prepared, board).unwrap();
        assert_eq!(found.point, Point { x: 284, y: 650 });
    }

    #[test]
    fn both_home_icons_are_checked_in_one_frame_at_absolute_coordinates() {
        let profile = AutomationProfile::default();
        let matcher = ImageTemplateMatcher::new(profile.templates.clone());
        let size = Size {
            width: 1920,
            height: 1080,
        };
        let board = matcher.search_rect(BOARD, size).unwrap();
        let fork = matcher.search_rect(FORK, size).unwrap();
        let frame = MatchFrame::bounds(home_search(board, fork), size);
        for (show_board, show_fork) in [(true, true), (false, true), (true, false), (false, false)]
        {
            let mut image =
                RgbaImage::from_pixel(frame.width, frame.height, Rgba([20, 24, 21, 255]));
            let checks = [(BOARD, board, show_board), (FORK, fork, show_fork)];
            for (name, search, visible) in checks {
                if visible {
                    let spec = &profile.templates[name];
                    let icon = home_icon(spec);
                    imageops::overlay(
                        &mut image,
                        &icon,
                        i64::from(search.x - frame.x),
                        i64::from(search.y - frame.y),
                    );
                }
            }
            let prepared = MatchFrame::new(&image, home_search(board, fork));
            for (name, search, visible) in checks {
                let result = matcher.verify_in_frame(name, &prepared, search);
                assert_eq!(result.is_ok(), visible, "{name} {result:?}");
                if let Ok(found) = result {
                    assert_eq!(
                        found.point,
                        Point {
                            x: search.x,
                            y: search.y
                        }
                    );
                }
            }
        }
    }
}
