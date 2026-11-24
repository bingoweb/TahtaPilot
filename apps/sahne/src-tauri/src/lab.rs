// X11 full-screen capture and in-memory JPEG framing for the laboratory.
// This runs only when a daemon lab request arrives and never writes image files.
#[cfg(unix)]
use x11rb::connection::Connection;
#[cfg(unix)]
use x11rb::protocol::xproto::{ConnectionExt, ImageFormat, VisualClass};

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[derive(serde::Serialize)]
pub struct ShotChunk {
    pub id: String,
    pub seq: usize,
    pub last: bool,
    pub b64: String,
}

#[cfg(unix)]
pub struct Captured {
    pub bytes: Vec<u8>,
    pub width: u16,
    pub height: u16,
}

pub fn bgrx_to_rgb(raw: &[u8], width: u16, height: u16) -> Result<Vec<u8>, &'static str> {
    let pixels = usize::from(width) * usize::from(height);
    if raw.len() != pixels * 4 {
        return Err("capture_failed");
    }
    let mut rgb = Vec::with_capacity(pixels * 3);
    for pixel in raw.as_chunks::<4>().0 {
        rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
    }
    Ok(rgb)
}

pub fn box_scale_rgb(
    rgb: &[u8],
    width: u16,
    height: u16,
    max_width: u16,
) -> Result<(Vec<u8>, u16, u16), &'static str> {
    if width == 0 || height == 0 || max_width == 0 ||
        rgb.len() != usize::from(width) * usize::from(height) * 3 {
        return Err("capture_failed");
    }
    let out_w = width.min(max_width);
    let out_h = if out_w == width {
        height
    } else {
        u16::try_from(((u32::from(height) * u32::from(out_w) + u32::from(width) / 2)
            / u32::from(width)).max(1)).map_err(|_| "capture_failed")?
    };
    if (out_w, out_h) == (width, height) {
        return Ok((rgb.to_vec(), width, height));
    }

    let (w, h, dw, dh) = (
        usize::from(width),
        usize::from(height),
        usize::from(out_w),
        usize::from(out_h),
    );
    let mut scaled = Vec::with_capacity(dw * dh * 3);
    for y in 0..dh {
        let y0 = y * h / dh;
        let y1 = ((y + 1) * h / dh).max(y0 + 1);
        for x in 0..dw {
            let x0 = x * w / dw;
            let x1 = ((x + 1) * w / dw).max(x0 + 1);
            let mut totals = [0u64; 3];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let base = (sy * w + sx) * 3;
                    for c in 0..3 {
                        totals[c] += u64::from(rgb[base + c]);
                    }
                }
            }
            let count = ((y1 - y0) * (x1 - x0)) as u64;
            for sum in totals {
                scaled.push(u8::try_from(sum / count).map_err(|_| "capture_failed")?);
            }
        }
    }
    Ok((scaled, out_w, out_h))
}

fn base64_standard(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let a = group[0];
        let b = *group.get(1).unwrap_or(&0);
        let c = *group.get(2).unwrap_or(&0);
        output.push(BASE64[usize::from(a >> 2)] as char);
        output.push(BASE64[usize::from(((a & 3) << 4) | (b >> 4))] as char);
        output.push(if group.len() > 1 {
            BASE64[usize::from(((b & 15) << 2) | (c >> 6))] as char
        } else { '=' });
        output.push(if group.len() > 2 { BASE64[usize::from(c & 63)] as char } else { '=' });
    }
    output
}

pub fn shot_chunks(id: &str, bytes: &[u8]) -> Vec<ShotChunk> {
    const RAW_PER_CHUNK: usize = 36 * 1024;
    let total = bytes.len().div_ceil(RAW_PER_CHUNK);
    bytes.chunks(RAW_PER_CHUNK).enumerate().map(|(seq, part)| ShotChunk {
        id: id.to_string(),
        seq,
        last: seq + 1 == total,
        b64: base64_standard(part),
    }).collect()
}

#[cfg(unix)]
pub fn capture_jpeg(frame: bool) -> Result<Captured, &'static str> {
    let (conn, _) = x11rb::connect(None).map_err(|_| "capture_failed")?;
    let setup = conn.setup();
    let screen = setup.roots.first().ok_or("capture_failed")?;
    let width = screen.width_in_pixels;
    let height = screen.height_in_pixels;
    let depth = screen.root_depth;
    if !matches!(depth, 24 | 32) ||
        !screen.allowed_depths.iter().any(|d| d.depth == depth &&
            d.visuals.iter().any(|v| v.visual_id == screen.root_visual &&
                v.class == VisualClass::TRUE_COLOR)) ||
        !setup.pixmap_formats.iter().any(|f| f.depth == depth && f.bits_per_pixel == 32) {
        return Err("unsupported_visual");
    }
    let reply = conn.get_image(ImageFormat::Z_PIXMAP, screen.root, 0, 0, width, height, !0)
        .map_err(|_| "capture_failed")?
        .reply().map_err(|_| "capture_failed")?;
    if reply.depth != depth || reply.visual != screen.root_visual {
        return Err("unsupported_visual");
    }
    let rgb = bgrx_to_rgb(&reply.data, width, height)?;
    let (pixels, width, height) = box_scale_rgb(&rgb, width, height, if frame { 960 } else { 1920 })?;
    let mut bytes = Vec::new();
    jpeg_encoder::Encoder::new(&mut bytes, if frame { 60 } else { 85 })
        .encode(&pixels, width, height, jpeg_encoder::ColorType::Rgb)
        .map_err(|_| "capture_failed")?;
    Ok(Captured { bytes, width, height })
}

// Pure laboratory image conversion tests; the X11 integration is not unit-tested here.
#[cfg(test)]
mod tests {
    use super::{bgrx_to_rgb as convert_bgrx, box_scale_rgb, shot_chunks};

    #[test]
    fn bgrx_to_rgb() {
        let data = [10, 20, 30, 255, 40, 50, 60, 0];
        assert_eq!(convert_bgrx(&data, 2, 1).unwrap(), vec![30, 20, 10, 60, 50, 40]);
        assert!(convert_bgrx(&data[..7], 2, 1).is_err());
    }

    #[test]
    fn box_scale_keeps_aspect() {
        let src = [
            10, 20, 30, 10, 20, 30, 20, 30, 40, 20, 30, 40,
            30, 40, 50, 30, 40, 50, 40, 50, 60, 40, 50, 60,
        ];
        let (pixels, width, height) = box_scale_rgb(&src, 4, 2, 2).unwrap();
        assert_eq!((width, height), (2, 1));
        assert_eq!(pixels, vec![20, 30, 40, 30, 40, 50]);
        let (_, width, height) = box_scale_rgb(&src, 4, 2, 1920).unwrap();
        assert_eq!((width, height), (4, 2));
    }

    #[test]
    fn chunks_are_48k_and_ordered() {
        let bytes: Vec<u8> = (0..251).cycle().take(100_000).collect();
        let chunks = shot_chunks("test-id", &bytes);
        assert_eq!(chunks.len(), 3);
        for (seq, chunk) in chunks.iter().enumerate() {
            assert_eq!(chunk.id, "test-id");
            assert_eq!(chunk.seq, seq);
            assert_eq!(chunk.last, seq == chunks.len() - 1);
            assert!(chunk.b64.len() <= 48 * 1024);
            if seq < chunks.len() - 1 {
                assert_eq!(chunk.b64.len(), 48 * 1024);
            }
        }
    }
}
