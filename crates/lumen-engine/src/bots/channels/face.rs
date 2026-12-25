//! A bot's name and face on its own services (BOTS-51): the words its profile shows, and its face as a picture: the
//! picture the person gave it, or its colour with its letters drawn in a plain block face, 256 pixels square.

use std::sync::Arc;

use lumen_proto::*;

use crate::engine::Engine;

/// What was set there: its name, face and brief, so it is set again only when one changed.
pub(super) fn signature(b: &Bot) -> String {
    format!("{}|{}|{}|{}|{}", b.name, b.face.color, b.face.initials, b.face.picture.as_deref().unwrap_or(""), b.brief.len())
}

/// The one-line description: who it is for.
pub(super) fn short(b: &Bot) -> String {
    format!("{}: a Lumen bot.", b.name)
}

/// The longer description: the first lines of its brief, and that it is a Lumen bot that answers its owner only.
pub(super) fn about(b: &Bot) -> String {
    let first: String = b.brief.lines().take(3).collect::<Vec<_>>().join(" ");
    let first = crate::util::cap_chars(first.trim(), 380);
    if first.is_empty() {
        format!("{} is a Lumen bot. It answers only the person who set it up.", b.name)
    } else {
        format!("{first}\n\nA Lumen bot. It answers only the person who set it up.")
    }
}

pub(super) fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Five by seven glyphs, a row a byte (the low five bits, left to right).
fn glyph(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 17, 25, 21, 19, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [6, 8, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 2, 12],
        _ => [0, 0, 4, 14, 4, 0, 0],
    }
}

fn colour(hex: &str) -> [u8; 3] {
    let h = hex.trim_start_matches('#');
    let p = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).unwrap_or(0x7c);
    [p(0), p(2), p(4)]
}

/// The face drawn: its colour, its letters in white or near-black (whichever reads better on it).
pub(super) fn drawn(b: &Bot) -> Vec<u8> {
    const SIZE: u32 = 256;
    let bg = colour(&b.face.color);
    let lum = 0.2126 * f64::from(bg[0]) + 0.7152 * f64::from(bg[1]) + 0.0722 * f64::from(bg[2]);
    let ink = if lum > 150.0 { [20u8, 20, 24] } else { [255u8, 255, 255] };
    let letters: Vec<char> = b.face.initials.chars().filter(|c| c.is_alphanumeric()).take(2).collect();
    let letters = if letters.is_empty() { b.name.chars().take(1).collect() } else { letters };
    let n = letters.len().max(1) as u32;
    // Each glyph 5 by 7 cells, a cell `s` pixels; one cell between letters.
    let s: u32 = if n == 1 { 18 } else { 13 };
    let w = n * 5 * s + (n - 1) * s;
    let (x0, y0) = ((SIZE - w) / 2, (SIZE - 7 * s) / 2);
    let mut img = image::RgbImage::from_pixel(SIZE, SIZE, image::Rgb(bg));
    for (i, c) in letters.iter().enumerate() {
        let g = glyph(*c);
        let gx = x0 + i as u32 * 6 * s;
        for (row, bits) in g.iter().enumerate() {
            for col in 0..5u32 {
                if bits & (1 << (4 - col)) != 0 {
                    for dy in 0..s {
                        for dx in 0..s {
                            img.put_pixel(gx + col * s + dx, y0 + row as u32 * s + dy, image::Rgb(ink));
                        }
                    }
                }
            }
        }
    }
    let mut out = std::io::Cursor::new(Vec::new());
    let _ = img.write_to(&mut out, image::ImageFormat::Png);
    out.into_inner()
}

/// The face as a PNG: the person's picture (made square and 256 pixels), or its colour and letters.
pub(super) async fn png(e: &Arc<Engine>, b: &Bot) -> Option<Vec<u8>> {
    if let Some(pid) = &b.face.picture
        && let Ok(Some(rec)) = e.store.attachment(pid).await
    {
        let path = e.attachment_path(&rec.attachment);
        if let Ok(bytes) = tokio::fs::read(&path).await
            && let Ok(img) = image::load_from_memory(&bytes)
        {
            let side = img.width().min(img.height());
            let sq = img.crop_imm((img.width() - side) / 2, (img.height() - side) / 2, side, side);
            let sq = sq.resize_exact(256, 256, image::imageops::FilterType::Triangle);
            let mut out = std::io::Cursor::new(Vec::new());
            if sq.write_to(&mut out, image::ImageFormat::Png).is_ok() {
                return Some(out.into_inner());
            }
        }
    }
    Some(drawn(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_as_the_standard() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }
}
