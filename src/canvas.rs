//! Bộ vẽ phần mềm nhỏ, khử răng cưa bằng hàm khoảng cách (SDF).
//! Dùng để vẽ logo mèo cho icon khay và giao diện cài đặt, không cần thư viện ngoài.

/// Màu dạng 0xAARRGGBB (alpha thẳng, không nhân trước).
pub type Color = u32;

pub const fn rgb(c: u32) -> Color {
    0xFF00_0000 | c
}

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    /// Điểm ảnh 0xAARRGGBB, hàng trên cùng trước. Trong bộ nhớ (little-endian)
    /// chính là thứ tự B, G, R, A mà DIB 32-bit của Windows dùng.
    pub pixels: Vec<u32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

pub const fn pt(x: f32, y: f32) -> Pt {
    Pt { x, y }
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Canvas { width, height, pixels: vec![0; width * height] }
    }

    pub fn clear(&mut self, c: Color) {
        self.pixels.fill(c);
    }

    fn blend(&mut self, x: usize, y: usize, c: Color, cov: f32) {
        let sa = ((c >> 24) as f32 / 255.0) * cov.clamp(0.0, 1.0);
        if sa <= 0.0 {
            return;
        }
        let d = &mut self.pixels[y * self.width + x];
        let da = (*d >> 24) as f32 / 255.0;
        let oa = sa + da * (1.0 - sa);
        let ch = |shift: u32| -> u32 {
            let s = ((c >> shift) & 0xFF) as f32;
            let dc = ((*d >> shift) & 0xFF) as f32;
            ((s * sa + dc * da * (1.0 - sa)) / oa).round().clamp(0.0, 255.0) as u32
        };
        let (r, g, b) = (ch(16), ch(8), ch(0));
        *d = ((oa * 255.0).round() as u32) << 24 | r << 16 | g << 8 | b;
    }

    /// Tô theo hàm khoảng cách có dấu `sd` (âm = bên trong) trong khung [x0,x1)×[y0,y1).
    fn fill_sdf(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Color, sd: impl Fn(f32, f32) -> f32) {
        let xs = (x0.floor().max(0.0)) as usize;
        let ys = (y0.floor().max(0.0)) as usize;
        let xe = (x1.ceil().max(0.0) as usize).min(self.width);
        let ye = (y1.ceil().max(0.0) as usize).min(self.height);
        for y in ys..ye {
            for x in xs..xe {
                let d = sd(x as f32 + 0.5, y as f32 + 0.5);
                let cov = 0.5 - d;
                if cov > 0.0 {
                    self.blend(x, y, c, cov);
                }
            }
        }
    }

    pub fn fill_round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        let (cx, cy, hx, hy) = (x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0);
        let r = r.min(hx).min(hy);
        self.fill_sdf(x - 1.0, y - 1.0, x + w + 1.0, y + h + 1.0, c, |px, py| {
            let qx = (px - cx).abs() - (hx - r);
            let qy = (py - cy).abs() - (hy - r);
            let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
            out + qx.max(qy).min(0.0) - r
        });
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, c: Color) {
        self.fill_sdf(cx - r - 1.0, cy - r - 1.0, cx + r + 1.0, cy + r + 1.0, c, |px, py| {
            ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r
        });
    }

    /// Nét vẽ đầu tròn, góc tròn qua các điểm.
    pub fn stroke(&mut self, pts: &[Pt], width: f32, c: Color) {
        if pts.is_empty() {
            return;
        }
        let hw = width / 2.0;
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in pts {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        self.fill_sdf(x0 - hw - 1.0, y0 - hw - 1.0, x1 + hw + 1.0, y1 + hw + 1.0, c, |px, py| {
            let mut best = f32::MAX;
            for i in 0..pts.len().max(2) - 1 {
                let a = pts[i];
                let b = pts[(i + 1).min(pts.len() - 1)];
                best = best.min(seg_dist(px, py, a, b));
            }
            best - hw
        });
    }

    /// Tô đa giác (khử răng cưa).
    pub fn fill_polygon(&mut self, pts: &[Pt], c: Color) {
        if pts.len() < 3 {
            return;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in pts {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        self.fill_sdf(x0 - 1.0, y0 - 1.0, x1 + 1.0, y1 + 1.0, c, |px, py| {
            let n = pts.len();
            let mut d = f32::MAX;
            let mut inside = false;
            let mut j = n - 1;
            for i in 0..n {
                let (a, b) = (pts[i], pts[j]);
                d = d.min(seg_dist(px, py, a, b));
                if (a.y > py) != (b.y > py) && px < (b.x - a.x) * (py - a.y) / (b.y - a.y) + a.x {
                    inside = !inside;
                }
                j = i;
            }
            if inside {
                -d
            } else {
                d
            }
        });
    }
}

fn seg_dist(px: f32, py: f32, a: Pt, b: Pt) -> f32 {
    let (bax, bay) = (b.x - a.x, b.y - a.y);
    let (pax, pay) = (px - a.x, py - a.y);
    let len2 = bax * bax + bay * bay;
    let h = if len2 > 0.0 { ((pax * bax + pay * bay) / len2).clamp(0.0, 1.0) } else { 0.0 };
    ((pax - bax * h).powi(2) + (pay - bay * h).powi(2)).sqrt()
}

/// Thêm đường cong bậc hai (không gồm điểm đầu) vào danh sách điểm.
pub fn quad_to(out: &mut Vec<Pt>, p0: Pt, c: Pt, p1: Pt, steps: usize) {
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        out.push(pt(u * u * p0.x + 2.0 * u * t * c.x + t * t * p1.x, u * u * p0.y + 2.0 * u * t * c.y + t * t * p1.y));
    }
}
