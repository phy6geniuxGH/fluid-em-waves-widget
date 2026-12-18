//! Minimal RGBA8 PNG writer for `--screenshot` (stored zlib blocks, no compression).
//! About 60 lines instead of a new image dependency (rule 8); size is irrelevant for
//! one-off media captures.

use std::io::{self, Write};
use std::path::Path;

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + u32::from(x)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Encode `rgba` (row-major, top row first, `w * h * 4` bytes) as PNG bytes.
pub fn encode(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    assert_eq!(
        rgba.len(),
        w as usize * h as usize * 4,
        "rgba size mismatch"
    );
    let row = w as usize * 4;
    // Filter byte 0 (none) before each row.
    let mut raw = Vec::with_capacity((row + 1) * h as usize);
    for line in rgba.chunks_exact(row.max(1)).take(h as usize) {
        raw.push(0);
        raw.extend_from_slice(line);
    }
    let mut z = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65_535).peekable();
    if blocks.peek().is_none() {
        z.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
    }
    while let Some(block) = blocks.next() {
        z.push(u8::from(blocks.peek().is_none()));
        let n = block.len() as u16;
        z.extend_from_slice(&n.to_le_bytes());
        z.extend_from_slice(&(!n).to_le_bytes());
        z.extend_from_slice(block);
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA, no interlace
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// Write a PNG atomically (temp file, then rename).
pub fn save(path: &Path, w: u32, h: u32, rgba: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("png.tmp");
    let result = std::fs::File::create(&tmp)
        .and_then(|mut f| f.write_all(&encode(w, h, rgba)))
        .and_then(|()| std::fs::rename(&tmp, path));
    if result.is_err() {
        // Never leave a partial temp file behind.
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_checksums() {
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn structure_and_chunk_crcs() {
        let (w, h) = (3u32, 2u32);
        let px: Vec<u8> = (0..w * h * 4).map(|i| i as u8).collect();
        let png = encode(w, h, &px);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), w);
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
        // Walk chunks and verify every CRC.
        let mut i = 8;
        while i < png.len() {
            let n = u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
            let body = &png[i + 4..i + 8 + n];
            let crc = u32::from_be_bytes(png[i + 8 + n..i + 12 + n].try_into().unwrap());
            assert_eq!(crc32(body), crc);
            i += 12 + n;
        }
        // Stored block carries the raw rows verbatim after the filter bytes.
        let idat = 8 + 25 + 8;
        let raw_start = idat + 2 + 5;
        assert_eq!(png[raw_start], 0);
        assert_eq!(&png[raw_start + 1..raw_start + 13], &px[..12]);
    }

    #[test]
    fn large_image_spans_multiple_stored_blocks() {
        let (w, h) = (200u32, 120u32); // 96,120 raw bytes > 65,535
        let png = encode(w, h, &vec![7; (w * h * 4) as usize]);
        assert!(png.len() > (w * h * 4) as usize);
    }
}
