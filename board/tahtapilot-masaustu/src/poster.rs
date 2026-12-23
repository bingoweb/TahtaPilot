//! The pictures of the pairing window (ADR 0052): the formal pairing poster
//! (ADR 0022) with its QR code, the same poster while the code is on its way,
//! and the page with the four digits. Each was rendered once from the HTML
//! next to its PNG in `assets/`; the code and the digits are drawn here.

use qrcode::{Color, EcLevel, QrCode};
use std::sync::LazyLock;

/// The poster, 1600x900 RGB, with an empty white card for the code.
const POSTER: &[u8] = include_bytes!("../assets/baglan-afis.png");
/// What the card says while the invite is on its way, 500x500.
const PREPARING: &[u8] = include_bytes!("../assets/baglan-bekle.png");
/// The code page, 1600x900, with four empty boxes and the "Reddet" button.
const CODE_PAGE: &[u8] = include_bytes!("../assets/baglan-kod.png");
/// The digits 0 to 9, one 220x300 cell each.
const DIGITS: &[u8] = include_bytes!("../assets/rakamlar.png");
/// The white card's top left corner and side on the poster, in pixels.
const CARD_X: usize = 920;
const CARD_Y: usize = 150;
const CARD_SIDE: usize = 600;
/// Where each digit's cell goes on the code page.
const DIGIT_X: [usize; 4] = [270, 550, 830, 1110];
const DIGIT_Y: usize = 325;
const DIGIT_W: usize = 220;
const DIGIT_H: usize = 300;
/// The "Reddet" button on the code page.
const REJECT: Rect = Rect {
    x: 650,
    y: 752,
    width: 300,
    height: 88,
};
/// Light modules around the code, as the QR standard asks.
const QUIET: usize = 4;
/// The dark modules: the poster's night colour, dark enough for any camera.
const INK: [u8; 3] = [0x0E, 0x2E, 0x50];

/// An area of a picture, in its own pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Rect {
    #[must_use]
    pub fn holds(&self, x: usize, y: usize) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

/// What the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// The code is on its way.
    Preparing,
    Qr,
    /// The four digits the phone asks for.
    Code([u8; 4]),
}

/// One page as raw RGB rows.
#[derive(Debug)]
pub struct Picture {
    pub page: Page,
    pub rgb: Vec<u8>,
    pub width: usize,
    pub height: usize,
    /// Where a tap rejects the pairing.
    pub reject: Option<Rect>,
}

/// RGB pixels with the width and height.
type Rgb = (Vec<u8>, usize, usize);

/// Each asset is decoded once; the pages paint onto copies.
static POSTER_RGB: LazyLock<Result<Rgb, String>> = LazyLock::new(|| decode(POSTER));
static PREPARING_RGB: LazyLock<Result<Rgb, String>> = LazyLock::new(|| decode(PREPARING));
static CODE_RGB: LazyLock<Result<Rgb, String>> = LazyLock::new(|| decode(CODE_PAGE));
static DIGITS_RGB: LazyLock<Result<Rgb, String>> = LazyLock::new(|| decode(DIGITS));

fn decode(bytes: &[u8]) -> Result<Rgb, String> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .map_err(|e| e.to_string())?;
    let mut rgb = vec![0; reader.output_buffer_size().ok_or("picture too large")?];
    let info = reader.next_frame(&mut rgb).map_err(|e| e.to_string())?;
    if info.color_type != png::ColorType::Rgb || info.bit_depth != png::BitDepth::Eight {
        return Err("picture is not 8-bit RGB".into());
    }
    rgb.truncate(info.buffer_size());
    Ok((rgb, info.width as usize, info.height as usize))
}

/// Copies `w`x`h` pixels from `source` at (`sx`, `sy`) to `target` at (`tx`, `ty`).
fn copy(
    target: &mut Rgb,
    (tx, ty): (usize, usize),
    source: &Rgb,
    (sx, sy): (usize, usize),
    w: usize,
    h: usize,
) {
    for row in 0..h {
        let from = ((sy + row) * source.1 + sx) * 3;
        let to = ((ty + row) * target.1 + tx) * 3;
        target.0[to..to + w * 3].copy_from_slice(&source.0[from..from + w * 3]);
    }
}

fn picture(page: Page, (rgb, width, height): Rgb, reject: Option<Rect>) -> Picture {
    Picture {
        page,
        rgb,
        width,
        height,
        reject,
    }
}

/// The poster that says the code is on its way.
///
/// # Errors
/// An asset cannot be read.
pub fn preparing() -> Result<Picture, String> {
    let mut poster = POSTER_RGB.clone()?;
    let card = PREPARING_RGB.as_ref().map_err(Clone::clone)?;
    let at = (
        CARD_X + (CARD_SIDE - card.1) / 2,
        CARD_Y + (CARD_SIDE - card.2) / 2,
    );
    copy(&mut poster, at, card, (0, 0), card.1, card.2);
    Ok(picture(Page::Preparing, poster, None))
}

/// The poster with `text` as a QR code in its card.
///
/// # Errors
/// When `text` is too long for a QR code, too dense for the card at 8 px a
/// module, or an asset cannot be read.
pub fn qr(text: &str) -> Result<Picture, String> {
    let code = QrCode::with_error_correction_level(text, EcLevel::M).map_err(|e| e.to_string())?;
    let modules = code.width();
    let colors = code.to_colors();
    let span = modules + 2 * QUIET;
    let scale = CARD_SIDE / span;
    if scale < 8 {
        return Err("the code is too dense for the poster".into());
    }
    let (mut rgb, width, height) = POSTER_RGB.clone()?;
    let side = span * scale;
    let left = CARD_X + (CARD_SIDE - side) / 2;
    let top = CARD_Y + (CARD_SIDE - side) / 2;
    let mut paint = |x0: usize, y0: usize, size: usize, color: [u8; 3]| {
        for y in y0..y0 + size {
            for x in x0..x0 + size {
                rgb[(y * width + x) * 3..(y * width + x) * 3 + 3].copy_from_slice(&color);
            }
        }
    };
    paint(left, top, side, [0xFF; 3]);
    for (i, color) in colors.iter().enumerate() {
        if *color == Color::Dark {
            let (mx, my) = (i % modules + QUIET, i / modules + QUIET);
            paint(left + mx * scale, top + my * scale, scale, INK);
        }
    }
    Ok(picture(Page::Qr, (rgb, width, height), None))
}

/// The code page with the four digits of `code`.
///
/// # Errors
/// `code` is not four digits, or an asset cannot be read.
pub fn code(code: &str) -> Result<Picture, String> {
    let digits: [u8; 4] = <[u8; 4]>::try_from(code.as_bytes())
        .ok()
        .filter(|d| d.iter().all(u8::is_ascii_digit))
        .ok_or("the code is not four digits")?;
    let mut page = CODE_RGB.clone()?;
    let cells = DIGITS_RGB.as_ref().map_err(Clone::clone)?;
    for (digit, x) in digits.iter().zip(DIGIT_X) {
        let cell = (usize::from(digit - b'0') * DIGIT_W, 0);
        copy(&mut page, (x, DIGIT_Y), cells, cell, DIGIT_W, DIGIT_H);
    }
    Ok(picture(Page::Code(digits), page, Some(REJECT)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(p: &Picture, x: usize, y: usize) -> &[u8] {
        &p.rgb[(y * p.width + x) * 3..(y * p.width + x) * 3 + 3]
    }

    #[test]
    fn the_assets_have_their_places() {
        let poster = decode(POSTER).unwrap();
        assert_eq!((poster.1, poster.2), (1600, 900));
        // The card's rounded corners stay out of the code's square: its
        // centre and an inner corner are white.
        for (x, y) in [(CARD_X + 300, CARD_Y + 300), (CARD_X + 30, CARD_Y + 30)] {
            assert_eq!(
                &poster.0[(y * 1600 + x) * 3..(y * 1600 + x) * 3 + 3],
                &[0xFF; 3]
            );
        }
        let card = decode(PREPARING).unwrap();
        assert_eq!((card.1, card.2), (500, 500));
        let digits = decode(DIGITS).unwrap();
        assert_eq!((digits.1, digits.2), (10 * DIGIT_W, DIGIT_H));
        let page = decode(CODE_PAGE).unwrap();
        assert_eq!((page.1, page.2), (1600, 900));
    }

    #[test]
    fn an_invite_lands_in_the_card_with_a_quiet_zone() {
        let url = format!("https://tahtapilot.example/i/{}", "A".repeat(43));
        let p = qr(&url).unwrap();
        assert_eq!(
            (p.page, p.width, p.height, p.reject),
            (Page::Qr, 1600, 900, None)
        );
        let span = QrCode::new(&url).unwrap().width() + 2 * QUIET;
        let scale = CARD_SIDE / span;
        assert!(scale >= 8, "readable from across the room");
        let left = CARD_X + (CARD_SIDE - span * scale) / 2;
        let top = CARD_Y + (CARD_SIDE - span * scale) / 2;
        // The quiet zone's top band is white, the finder pattern's corner is ink.
        for y in top..top + QUIET * scale {
            for x in left..left + span * scale {
                assert_eq!(pixel(&p, x, y), &[0xFF; 3]);
            }
        }
        assert_eq!(pixel(&p, left + QUIET * scale, top + QUIET * scale), &INK);
    }

    #[test]
    fn the_card_says_it_waits_for_the_code() {
        let p = preparing().unwrap();
        assert_eq!(p.page, Page::Preparing);
        let poster = decode(POSTER).unwrap();
        assert_ne!(p.rgb, poster.0);
    }

    #[test]
    fn the_digits_fill_their_boxes() {
        let p = code("0427").unwrap();
        assert_eq!(p.page, Page::Code(*b"0427"));
        assert_eq!(p.reject, Some(REJECT));
        let cells = decode(DIGITS).unwrap();
        // The third box holds the "2" cell, pixel for pixel.
        for y in 0..DIGIT_H {
            for x in 0..DIGIT_W {
                let at = (y * cells.1 + 2 * DIGIT_W + x) * 3;
                assert_eq!(pixel(&p, DIGIT_X[2] + x, DIGIT_Y + y), &cells.0[at..at + 3]);
            }
        }
        assert!(code("42").is_err());
        assert!(code("12a4").is_err());
    }

    #[test]
    fn a_tap_is_judged_by_the_button() {
        assert!(REJECT.holds(650, 752) && REJECT.holds(949, 839));
        assert!(!REJECT.holds(950, 800) && !REJECT.holds(800, 751));
    }

    #[test]
    fn too_long_text_is_refused() {
        assert!(qr(&"x".repeat(5000)).is_err());
        assert!(qr(&"x".repeat(600)).is_err(), "too dense for the card");
    }
}
