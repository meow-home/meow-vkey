//! Logo đầu mèo MeowVKey, theo dáng logo meow-coding (hệ toạ độ 64×64).

use crate::canvas::{pt, quad_to, rgb, Canvas, Color, Pt};

pub const TILE: Color = rgb(0xECECEC);
pub const HEAD: Color = rgb(0x1B1E23);
pub const HEAD_OFF: Color = rgb(0x5F5E5A);
pub const BLUE: Color = rgb(0x3B8BF5);
pub const ORANGE: Color = rgb(0xF7941D);
pub const E_STROKE: Color = rgb(0xD3D1C7);

#[derive(Clone, Copy, Debug, Default)]
pub struct LogoStyle {
    /// true: chữ V xanh + dấu sắc cam; false: đầu xám chữ E.
    pub vietnamese: bool,
    /// Huy hiệu cam góc dưới phải khi đang chạy quyền Admin.
    pub admin: bool,
    /// Vẽ ô nền xám bo góc phía sau.
    pub tile: bool,
    /// Nét đậm hơn cho icon nhỏ (khay hệ thống).
    pub bold: bool,
}

/// Đường viền đầu mèo, đã chia nhỏ đường cong.
pub fn head_outline() -> Vec<Pt> {
    let mut p = vec![pt(8.0, 28.0)];
    quad_to(&mut p, pt(8.0, 28.0), pt(8.0, 20.0), pt(16.0, 20.0), 8);
    p.push(pt(19.0, 10.5));
    quad_to(&mut p, pt(19.0, 10.5), pt(20.0, 9.0), pt(21.2, 10.5), 4);
    p.push(pt(27.0, 20.0));
    p.push(pt(37.0, 20.0));
    p.push(pt(42.8, 10.5));
    quad_to(&mut p, pt(42.8, 10.5), pt(44.0, 9.0), pt(45.0, 10.5), 4);
    p.push(pt(48.0, 20.0));
    quad_to(&mut p, pt(48.0, 20.0), pt(56.0, 20.0), pt(56.0, 28.0), 8);
    p.push(pt(56.0, 48.0));
    quad_to(&mut p, pt(56.0, 48.0), pt(56.0, 56.0), pt(48.0, 56.0), 8);
    p.push(pt(16.0, 56.0));
    quad_to(&mut p, pt(16.0, 56.0), pt(8.0, 56.0), pt(8.0, 48.0), 8);
    p
}

/// Vẽ logo vào ô vuông (x, y, size) tính bằng điểm ảnh.
pub fn draw_logo(c: &mut Canvas, x: f32, y: f32, size: f32, st: LogoStyle) {
    // Không có ô nền thì phóng to đầu mèo cho đầy khung.
    let (vx, vy, vs) = if st.tile { (0.0, 0.0, 64.0) } else { (6.0, 7.0, 52.0) };
    let k = size / vs;
    let m = |p: Pt| pt(x + (p.x - vx) * k, y + (p.y - vy) * k);
    let ms = |pts: &[(f32, f32)]| pts.iter().map(|&(a, b)| m(pt(a, b))).collect::<Vec<_>>();

    if st.tile {
        c.fill_round_rect(x, y, size, size, size * 18.0 / 64.0, TILE);
    }
    let head: Vec<Pt> = head_outline().into_iter().map(m).collect();
    c.fill_polygon(&head, if st.vietnamese { HEAD } else { HEAD_OFF });

    let w = if st.bold { 7.0 } else { 5.0 } * k;
    if st.vietnamese {
        let v = if st.bold { [(18.5, 30.0), (32.0, 48.0), (45.5, 30.0)] } else { [(20.0, 31.0), (32.0, 47.0), (44.0, 31.0)] };
        c.stroke(&ms(&v), w, BLUE);
        let acc = if st.bold { [(35.0, 25.0), (41.0, 21.0)] } else { [(34.0, 25.5), (40.5, 21.0)] };
        c.stroke(&ms(&acc), if st.bold { 5.5 } else { 4.5 } * k, ORANGE);
    } else {
        c.stroke(&ms(&[(38.0, 30.0), (26.0, 30.0), (26.0, 47.0), (38.0, 47.0)]), w, E_STROKE);
        c.stroke(&ms(&[(26.0, 38.5), (35.0, 38.5)]), w, E_STROKE);
    }

    if st.admin {
        let p = m(pt(52.0, 52.0));
        let r = 11.0 * k;
        c.fill_circle(p.x, p.y, r + 2.5 * k, if st.tile { TILE } else { rgb(0xFFFFFF) });
        c.fill_circle(p.x, p.y, r, ORANGE);
        if size >= 24.0 {
            c.stroke(&ms(&[(47.5, 52.0), (50.8, 55.3), (56.5, 49.0)]), 2.8 * k, HEAD);
        }
    }
}

pub const TRAY_VI_BG: Color = rgb(0x3B8BF5);
pub const TRAY_EN_BG: Color = rgb(0x6B6A66);
const WHITE: Color = rgb(0xFFFFFF);

/// Icon khay hệ thống: ô vuông bo góc với chữ V/E thật to, dễ nhìn ở cỡ 16-24px.
pub fn draw_tray_icon(c: &mut Canvas, x: f32, y: f32, size: f32, vietnamese: bool, admin: bool) {
    let k = size / 64.0;
    let m = |a: f32, b: f32| pt(x + a * k, y + b * k);
    c.fill_round_rect(x + 1.0 * k, y + 1.0 * k, 62.0 * k, 62.0 * k, 15.0 * k, if vietnamese { TRAY_VI_BG } else { TRAY_EN_BG });
    let w = 11.0 * k;
    if vietnamese {
        c.stroke(&[m(13.0, 20.0), m(32.0, 52.0), m(51.0, 20.0)], w, WHITE);
        // dấu sắc cam, chỉ vẽ khi icon đủ lớn để không bị nhoè
        if size >= 20.0 {
            c.stroke(&[m(35.0, 13.5), m(42.0, 7.0)], 7.0 * k, ORANGE);
        }
    } else {
        c.stroke(&[m(46.0, 12.5), m(19.0, 12.5), m(19.0, 51.5), m(46.0, 51.5)], w, WHITE);
        c.stroke(&[m(19.0, 32.0), m(41.0, 32.0)], w, WHITE);
    }
    if admin {
        c.fill_circle(x + 52.0 * k, y + 52.0 * k, 13.0 * k, WHITE);
        c.fill_circle(x + 52.0 * k, y + 52.0 * k, 10.0 * k, ORANGE);
    }
}
