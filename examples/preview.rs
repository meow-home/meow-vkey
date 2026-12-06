//! Xuất ảnh xem trước logo: `cargo run --example preview -- out.png`

use vkey::canvas::{rgb, Canvas};
use vkey::logo::{draw_logo, draw_tray_icon, LogoStyle};

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "preview.png".into());
    let mut c = Canvas::new(560, 260);
    c.clear(rgb(0xFFFFFF));
    let mut x = 10.0;
    for (vi, admin) in [(true, false), (false, false), (true, true)] {
        draw_tray_icon(&mut c, x, 10.0, 128.0, vi, admin);
        x += 140.0;
    }
    // Cỡ khay hệ thống, trên nền sáng và tối
    let mut x = 10.0;
    for bg in [0xF3F3F3u32, 0x202020] {
        c.fill_round_rect(x, 150.0, 260.0, 100.0, 8.0, rgb(bg));
        let mut ix = x + 10.0;
        // hàng trên: icon mới; hàng dưới: icon đầu mèo cũ để so sánh
        for size in [16.0, 20.0, 24.0, 32.0] {
            for (vi, admin) in [(true, false), (false, false), (true, true)] {
                draw_tray_icon(&mut c, ix, 160.0 + (32.0 - size), size, vi, admin);
                draw_logo(&mut c, ix, 205.0 + (32.0 - size), size, LogoStyle { vietnamese: vi, admin, tile: true, bold: true });
                ix += size + 4.0;
                if ix > x + 240.0 {
                    break;
                }
            }
        }
        x += 280.0;
    }
    std::fs::write(&out, png(&c)).unwrap();
    println!("{out}");
}

fn png(c: &Canvas) -> Vec<u8> {
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend(data);
        out.extend(&body);
        out.extend(crc(&body).to_be_bytes());
    }
    let mut raw = Vec::new();
    for y in 0..c.height {
        raw.push(0u8);
        for x in 0..c.width {
            let p = c.pixels[y * c.width + x];
            raw.extend([(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]);
        }
    }
    // zlib, khối "stored" không nén
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (i, b) in blocks.iter().enumerate() {
        z.push((i + 1 == blocks.len()) as u8);
        z.extend((b.len() as u16).to_le_bytes());
        z.extend((!(b.len() as u16)).to_le_bytes());
        z.extend(*b);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend((c.width as u32).to_be_bytes());
    ihdr.extend((c.height as u32).to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}
