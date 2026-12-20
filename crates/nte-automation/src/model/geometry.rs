use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub fn right(self) -> i32 {
        self.x + self.width as i32
    }

    pub fn bottom(self) -> i32 {
        self.y + self.height as i32
    }

    pub fn expand(self, padding: Point) -> Self {
        Self {
            x: self.x - padding.x,
            y: self.y - padding.y,
            width: self.width.saturating_add((padding.x.max(0) as u32) * 2),
            height: self.height.saturating_add((padding.y.max(0) as u32) * 2),
        }
    }

    pub fn clamp(self, size: Size) -> Self {
        let left = self.x.clamp(0, size.width as i32);
        let top = self.y.clamp(0, size.height as i32);
        let right = self.right().clamp(left + 1, size.width as i32);
        let bottom = self.bottom().clamp(top + 1, size.height as i32);
        Self {
            x: left,
            y: top,
            width: (right - left).max(1) as u32,
            height: (bottom - top).max(1) as u32,
        }
    }

    pub fn size(self) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }

    pub fn center(self) -> Point {
        Point {
            x: self.x + self.width as i32 / 2,
            y: self.y + self.height as i32 / 2,
        }
    }
}
