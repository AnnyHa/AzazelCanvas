use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Area {
    pub const FULL: Self = Self {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    pub const ECHO: Self = Self {
        x: 160,
        y: 112,
        w: 512,
        h: 944,
    };
    pub fn valid(self) -> bool {
        self.x >= 0
            && self.y >= 0
            && (1..=1920).contains(&self.w)
            && (1..=1080).contains(&self.h)
            && self.x <= 1920 - self.w
            && self.y <= 1080 - self.h
    }
    pub fn translate(self, dx: i32, dy: i32) -> Self {
        Self {
            x: (self.x + dx).clamp(0, 1920 - self.w),
            y: (self.y + dy).clamp(0, 1080 - self.h),
            ..self
        }
    }
    pub fn edges(self, side: (i8, i8), dx: i32, dy: i32) -> Self {
        let (mut l, mut t, mut r, mut b) = (self.x, self.y, self.x + self.w, self.y + self.h);
        match side.0 {
            -1 => l = (l + dx).clamp(0, r - 1),
            1 => r = (r + dx).clamp(l + 1, 1920),
            _ => {}
        }
        match side.1 {
            -1 => t = (t + dy).clamp(0, b - 1),
            1 => b = (b + dy).clamp(t + 1, 1080),
            _ => {}
        }
        Self {
            x: l,
            y: t,
            w: r - l,
            h: b - t,
        }
    }
    pub fn between(a: (i32, i32), b: (i32, i32)) -> Self {
        let (x, y) = (a.0.min(b.0).clamp(0, 1919), a.1.min(b.1).clamp(0, 1079));
        Self {
            x,
            y,
            w: (a.0.max(b.0).min(1920) - x).max(1),
            h: (a.1.max(b.1).min(1080) - y).max(1),
        }
    }
    pub fn hit(self, (x, y): (i32, i32), radius: i32) -> Option<(i8, i8)> {
        let axis = |v: i32, l: i32, len: i32| {
            let r = l + len;
            if v < l - radius || v > r + radius {
                None
            } else if (v - l).abs().min((v - r).abs()) <= radius {
                Some(if (v - l).abs() <= (v - r).abs() {
                    -1
                } else {
                    1
                })
            } else {
                Some(0)
            }
        };
        Some((axis(x, self.x, self.w)?, axis(y, self.y, self.h)?))
    }
}
