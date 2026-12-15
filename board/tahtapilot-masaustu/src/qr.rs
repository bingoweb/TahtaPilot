//! The pairing QR as a PNG: the notification server shows no images (Step
//! 5.1), so the board's image viewer opens it (ADR 0020 §6).

use qrcode::{Color, EcLevel, QrCode};

/// Light modules around the code, as the QR standard asks.
const QUIET: usize = 4;
/// The image's side aims at this many pixels; the viewer scales it to fit.
const TARGET: usize = 960;

/// A black on white PNG of `text`, at least 8 px per module.
///
/// # Errors
/// When `text` is too long for a QR code or the PNG cannot be written.
pub fn png(text: &str) -> Result<Vec<u8>, String> {
    let code = QrCode::with_error_correction_level(text, EcLevel::M).map_err(|e| e.to_string())?;
    let modules = code.width();
    let colors = code.to_colors();
    let span = modules + 2 * QUIET;
    let scale = (TARGET / span).max(8);
    let side = span * scale;
    let mut pixels = vec![0xFF_u8; side * side];
    for (i, color) in colors.iter().enumerate() {
        if *color != Color::Dark {
            continue;
        }
        let (mx, my) = (i % modules + QUIET, i / modules + QUIET);
        for y in my * scale..(my + 1) * scale {
            pixels[y * side + mx * scale..y * side + (mx + 1) * scale].fill(0);
        }
    }
    let side32 = u32::try_from(side).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, side32, side32);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer
        .write_image_data(&pixels)
        .map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invite_becomes_a_square_png_with_a_quiet_zone() {
        let url = format!("https://tahtapilot.example/i/{}", "A".repeat(43));
        let bytes = png(&url).unwrap();
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!(info.width, info.height);
        assert!(info.width >= 600, "readable from across the room");
        let side = info.width as usize;
        let scale = side / (QrCode::new(&url).unwrap().width() + 2 * QUIET);
        // The quiet zone is white, the finder pattern's corner is black.
        assert!(buf[..side * QUIET * scale].iter().all(|&p| p == 0xFF));
        assert_eq!(buf[QUIET * scale * side + QUIET * scale], 0);
    }

    #[test]
    fn too_long_text_is_refused() {
        assert!(png(&"x".repeat(5000)).is_err());
    }
}
