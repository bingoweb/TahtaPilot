//! Files for scenarios: made up, or a copy no earlier one equals, so the
//! board cannot answer from its store; padded to a size when asked.

use std::{
    fmt::Write as _,
    io::{self, Cursor, Write as _},
};

use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

/// The server's own limit for one file.
const LARGEST: usize = 90 << 20;

fn random(n: usize) -> io::Result<Vec<u8>> {
    let mut bytes = vec![0; n];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    Ok(bytes)
}

/// A one-page PDF or a 1600×1200 photo.
pub fn generate(kind: &str) -> Result<Vec<u8>, String> {
    match kind {
        "pdf" => Ok(pdf().into_bytes()),
        "jpg" => photo().map_err(|e| e.to_string()),
        _ => Err(format!("cannot make a {kind:?} file")),
    }
}

fn photo() -> Result<Vec<u8>, jpeg_encoder::EncodingError> {
    const WIDTH: u16 = 1600;
    const HEIGHT: u16 = 1200;
    let shade = |at: u16, of: u16| u8::try_from(u32::from(at) * 255 / u32::from(of)).unwrap_or(255);
    let mut pixels = Vec::with_capacity(usize::from(WIDTH) * usize::from(HEIGHT) * 3);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            pixels.extend([
                shade(x, WIDTH - 1),
                shade(y, HEIGHT - 1),
                shade(x + y, WIDTH + HEIGHT - 2),
            ]);
        }
    }
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 85).encode(
        &pixels,
        WIDTH,
        HEIGHT,
        jpeg_encoder::ColorType::Rgb,
    )?;
    Ok(out)
}

fn pdf() -> String {
    let content = "BT /F1 24 Tf 72 750 Td (TahtaPilot Kapi 2 olcumu) Tj ET\n";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{content}endstream", content.len()),
    ];
    let mut out = "%PDF-1.4\n".to_owned();
    let mut table = String::new();
    for (i, object) in objects.iter().enumerate() {
        let _ = writeln!(table, "{:010} 00000 n ", out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", i + 1);
    }
    let (count, xref) = (objects.len() + 1, out.len());
    let _ = write!(
        out,
        "xref\n0 {count}\n0000000000 65535 f \n{table}trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out
}

/// A copy of `source` that still opens, differs from every other copy and is
/// at least `size` bytes long.
pub fn unique(source: &[u8], extension: &str, size: usize) -> Result<Vec<u8>, String> {
    if size.max(source.len()) > LARGEST {
        return Err("the file would be too large".to_owned());
    }
    let padding = size.saturating_sub(source.len());
    let copy = match extension {
        "mp4" => in_mp4(source, padding),
        "jpg" => in_jpeg(source, padding),
        "pdf" => in_pdf(source, padding),
        "docx" | "pptx" => in_zip(source, padding),
        _ => return Err(format!("cannot change a {extension:?} file")),
    };
    copy.map_err(|e| format!("{extension} copy: {e}"))
}

/// A `free` box at the end, which players skip.
fn in_mp4(source: &[u8], padding: usize) -> io::Result<Vec<u8>> {
    let len = padding.max(24);
    let mut out = source.to_vec();
    out.extend(u32::try_from(len).map_err(io::Error::other)?.to_be_bytes());
    out.extend(b"free");
    out.extend(random(len - 8)?);
    Ok(out)
}

/// Comment segments after the start marker, up to 65,533 bytes each.
fn in_jpeg(source: &[u8], padding: usize) -> io::Result<Vec<u8>> {
    let (start, rest) = source
        .split_at_checked(2)
        .filter(|(start, _)| *start == [0xff, 0xd8])
        .ok_or_else(|| io::Error::other("not a JPEG file"))?;
    let mut out = start.to_vec();
    for chunk in random(padding.max(16))?.chunks(65_533) {
        out.extend([0xff, 0xfe]);
        let len = u16::try_from(chunk.len() + 2).map_err(io::Error::other)?;
        out.extend(len.to_be_bytes());
        out.extend(chunk);
    }
    out.extend(rest);
    Ok(out)
}

/// Comment lines before the trailer; the table they follow stays in place.
fn in_pdf(source: &[u8], padding: usize) -> io::Result<Vec<u8>> {
    const MARK: &[u8] = b"startxref";
    let at = source
        .windows(MARK.len())
        .rposition(|w| w == MARK)
        .filter(|&at| at > 0 && matches!(source[at - 1], b'\n' | b'\r'))
        .ok_or_else(|| io::Error::other("no startxref line"))?;
    let mut out = source[..at].to_vec();
    for chunk in random(padding.max(32).div_ceil(2))?.chunks(500) {
        writeln!(out, "%{}", hex(chunk))?;
    }
    out.extend(&source[at..]);
    Ok(out)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// One more stored entry, which Office programs ignore.
fn in_zip(source: &[u8], padding: usize) -> io::Result<Vec<u8>> {
    let mut zip = ZipWriter::new_append(Cursor::new(source.to_vec()))?;
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    zip.start_file("tp-unique.bin", stored)?;
    zip.write_all(&random(padding.max(16))?)?;
    Ok(zip.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    /// Two copies, both at least as long as asked and unlike each other.
    fn copies(source: &[u8], extension: &str) -> Vec<u8> {
        let size = source.len() + 100_000;
        let [a, b] = [0; 2].map(|_| unique(source, extension, size).unwrap());
        assert!(a.len() >= size && b.len() >= size && a != b, "{extension}");
        let small = unique(source, extension, 0).unwrap();
        assert!(small.len() > source.len() && small.len() < source.len() + 500);
        a
    }

    #[test]
    fn a_pdf_keeps_its_table() {
        let source = generate("pdf").unwrap();
        let copy = String::from_utf8(copies(&source, "pdf")).unwrap();
        let source = String::from_utf8(source).unwrap();
        for pdf in [&source, &copy] {
            let (_, tail) = pdf.rsplit_once("startxref\n").unwrap();
            let (xref, end) = tail.split_once('\n').unwrap();
            assert_eq!(end, "%%EOF\n");
            let table = &pdf[xref.parse::<usize>().unwrap()..];
            assert!(table.starts_with("xref\n0 6\n"));
            for (i, line) in table.lines().skip(3).take(5).enumerate() {
                assert_eq!(line.len(), 19, "{line:?}");
                let at: usize = line[..10].parse().unwrap();
                assert!(pdf[at..].starts_with(&format!("{} 0 obj\n", i + 1)));
            }
        }
        assert!(source.contains("(TahtaPilot Kapi 2 olcumu)"));
    }

    #[test]
    fn a_photo_keeps_its_picture() {
        let source = generate("jpg").unwrap();
        let copy = copies(&source, "jpg");
        // Walks the segments to the frame header, as a decoder does.
        let mut at = 2;
        while !matches!(copy[at + 1], 0xc0..=0xc2) {
            assert_eq!(copy[at], 0xff);
            at += 2 + usize::from(u16::from_be_bytes([copy[at + 2], copy[at + 3]]));
        }
        let size = |i| u16::from_be_bytes([copy[at + i], copy[at + i + 1]]);
        assert_eq!((size(7), size(5)), (1600, 1200));
        assert!(copy.ends_with(&source[2..]));
    }

    #[test]
    fn an_office_file_still_opens() {
        let text = "<?xml version=\"1.0\"?><w:document/>".repeat(50);
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("word/document.xml", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(text.as_bytes()).unwrap();
        let source = zip.finish().unwrap().into_inner();

        let mut zip = zip::ZipArchive::new(Cursor::new(copies(&source, "docx"))).unwrap();
        let mut kept = String::new();
        zip.by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut kept)
            .unwrap();
        assert_eq!(kept, text);
        assert!(zip.by_name("tp-unique.bin").unwrap().size() >= 100_000);
    }

    #[test]
    fn a_video_ends_with_a_free_box() {
        let source = b"an mp4 file".as_slice();
        let copy = copies(source, "mp4");
        let free = copy.strip_prefix(source).unwrap();
        let len = u32::from_be_bytes(*free.first_chunk().unwrap());
        assert_eq!((len as usize, &free[4..8]), (free.len(), &b"free"[..]));
    }

    #[test]
    fn refuses_what_it_cannot_make() {
        assert!(generate("docx").is_err());
        assert!(unique(b"text", "txt", 0).is_err());
        assert!(unique(b"not a photo", "jpg", 0).is_err());
        assert!(unique(b"x", "mp4", LARGEST + 1).is_err());
    }
}
