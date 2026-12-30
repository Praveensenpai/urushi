use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use crate::error::AppError;

const GLYPH_W: usize = 5;
const GLYPH_H: usize = 7;
const BG_RGBA: [u8; 4] = [0x10, 0x10, 0x14, 0xE6];
const BORDER_RGBA: [u8; 4] = [0x40, 0x40, 0x43, 0xFF];
const TEXT_RGBA: [u8; 4] = [0xF2, 0xF1, 0xEE, 0xFF];

/// Writes a dark label badge PNG matching Urushi's palette without requiring libfreetype.
pub fn write_label_badge(path: &Path, text: &str, accent: [u8; 4]) -> Result<(), AppError> {
    let scale = 2usize;
    let pad_x = 10usize;
    let pad_y = 6usize;
    let accent_w = 4usize;
    let gap = 1usize;
    let upper = text.to_ascii_uppercase();
    let chars: Vec<char> = upper.chars().collect();
    let text_w = chars.len() * (GLYPH_W + gap) * scale;
    let width = (accent_w + pad_x + text_w + pad_x).max(16);
    let height = (GLYPH_H * scale + pad_y * 2).max(16);
    let mut pixels = vec![0u8; width * height * 4];

    fill_badge_chrome(&mut pixels, width, height, accent_w, accent);
    let start_x = accent_w + pad_x;
    for (i, ch) in chars.iter().enumerate() {
        let gx = start_x + i * (GLYPH_W + gap) * scale;
        draw_glyph(&mut pixels, width, (gx, pad_y), glyph_bits(*ch), scale);
    }
    save_rgba_png(path, width as u32, height as u32, &pixels)
}

fn fill_badge_chrome(
    buf: &mut [u8],
    width: usize,
    height: usize,
    accent_w: usize,
    accent: [u8; 4],
) {
    for y in 0..height {
        for x in 0..width {
            let color = if x < accent_w {
                accent
            } else if x == 0 || y == 0 || x + 1 == width || y + 1 == height {
                BORDER_RGBA
            } else {
                BG_RGBA
            };
            put_px(buf, width, x, y, color);
        }
    }
}

fn draw_glyph(buf: &mut [u8], width: usize, origin: (usize, usize), rows: [u8; 7], scale: usize) {
    let (ox, oy) = origin;
    for (ry, bits) in rows.iter().enumerate() {
        for rx in 0..GLYPH_W {
            if (bits & (1 << (GLYPH_W - 1 - rx))) == 0 {
                continue;
            }
            fill_scaled_pixel(buf, width, (ox + rx * scale, oy + ry * scale), scale);
        }
    }
}

fn fill_scaled_pixel(buf: &mut [u8], width: usize, origin: (usize, usize), scale: usize) {
    let (px, py) = origin;
    for sy in 0..scale {
        for sx in 0..scale {
            put_px(buf, width, px + sx, py + sy, TEXT_RGBA);
        }
    }
}

fn put_px(buf: &mut [u8], width: usize, x: usize, y: usize, rgba: [u8; 4]) {
    let idx = (y * width + x) * 4;
    if idx + 4 <= buf.len() {
        buf[idx..idx + 4].copy_from_slice(&rgba);
    }
}

fn save_rgba_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), AppError> {
    let file = File::create(path)?;
    let writer = BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut png_writer = encoder
        .write_header()
        .map_err(|err| AppError::InvalidOutput(format!("badge png header failed: {err}")))?;
    png_writer
        .write_image_data(rgba)
        .map_err(|err| AppError::InvalidOutput(format!("badge png write failed: {err}")))?;
    png_writer
        .finish()
        .map_err(|err| AppError::InvalidOutput(format!("badge png finish failed: {err}")))?;
    Ok(())
}

fn glyph_bits(ch: char) -> [u8; 7] {
    match ch {
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '6' => [
            0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'D' => [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        '/' => [
            0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000,
        ],
        _ => [0; 7],
    }
}

#[cfg(test)]
mod tests {
    use super::write_label_badge;

    #[test]
    fn writes_valid_badge_png() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("badge.png");
        write_label_badge(&path, "60 FPS / SHADERS", [0xD8, 0xB4, 0xFE, 0xFF])
            .expect("write badge");
        let bytes = std::fs::read(&path).expect("read badge");
        assert!(bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));
        assert!(bytes.len() > 100);
    }
}
