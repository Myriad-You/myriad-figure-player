//! The atlas as pixels: read from the package's PNG, written back the same way every time (docs/format.md §7).

use std::io::Cursor;

/// 8-bit RGBA, straight alpha, rows top to bottom.
pub(crate) struct Atlas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// The largest atlas the format stores (8192 a side), with room for the decoder's own buffers.
const MAX_DECODE_BYTES: usize = 8192 * 8192 * 4 + (16 << 20);

pub(crate) fn read(png_bytes: &[u8]) -> Result<Atlas, String> {
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(png_bytes), png::Limits { bytes: MAX_DECODE_BYTES });
    decoder.set_transformations(png::Transformations::IDENTITY);
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let info = reader.info();
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight || info.interlaced {
        return Err("the atlas must be 8-bit RGBA, not interlaced".into());
    }
    let (width, height) = (info.width, info.height);
    let size = reader.output_buffer_size().ok_or("the atlas is too large")?;
    let mut pixels = vec![0; size];
    let frame = reader.next_frame(&mut pixels).map_err(|error| error.to_string())?;
    pixels.truncate(frame.buffer_size());
    if pixels.len() != width as usize * height as usize * 4 {
        return Err("the atlas's rows are not packed".into());
    }
    Ok(Atlas { width, height, pixels })
}

/// One encoding, fixed, written here rather than through `png`'s encoder: `png` compresses through flate2, whose
/// backend is whatever a host's other crates switch on, and two backends write two different streams. So: each row
/// filtered by the same rule (the filter whose bytes, read as signed, sum smallest; the lowest filter type on a tie),
/// compressed by the pinned miniz_oxide at level 6, in one IDAT.
pub(crate) fn write(atlas: &Atlas) -> Result<Vec<u8>, String> {
    let (width, height) = (atlas.width as usize, atlas.height as usize);
    if width == 0 || height == 0 || atlas.pixels.len() != width * height * 4 {
        return Err("the atlas's pixels do not fill it".into());
    }
    let row = width * 4;
    let mut filtered = Vec::with_capacity((row + 1) * height);
    let mut candidate = vec![0u8; row];
    let mut best = vec![0u8; row];
    let zero = vec![0u8; row];
    for y in 0..height {
        let line = &atlas.pixels[y * row..(y + 1) * row];
        let above = if y == 0 { &zero[..] } else { &atlas.pixels[(y - 1) * row..y * row] };
        let mut best_type = 0u8;
        let mut best_cost = u64::MAX;
        for kind in 0..5u8 {
            for i in 0..row {
                let left = if i >= 4 { line[i - 4] } else { 0 };
                let up = above[i];
                let corner = if i >= 4 { above[i - 4] } else { 0 };
                let predicted = match kind {
                    0 => 0,
                    1 => left,
                    2 => up,
                    3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                    _ => paeth(left, up, corner),
                };
                candidate[i] = line[i].wrapping_sub(predicted);
            }
            let cost = candidate.iter().map(|byte| u64::from((*byte as i8).unsigned_abs())).sum();
            if cost < best_cost {
                best_cost = cost;
                best_type = kind;
                best.copy_from_slice(&candidate);
            }
        }
        filtered.push(best_type);
        filtered.extend_from_slice(&best);
    }
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&filtered, 6);
    let mut bytes = Vec::with_capacity(compressed.len() + 64);
    bytes.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&atlas.width.to_be_bytes());
    header.extend_from_slice(&atlas.height.to_be_bytes());
    // 8-bit, RGBA, deflate, adaptive filtering, not interlaced.
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut bytes, b"IHDR", &header)?;
    chunk(&mut bytes, b"IDAT", &compressed)?;
    chunk(&mut bytes, b"IEND", &[])?;
    Ok(bytes)
}

fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let estimate = i16::from(left) + i16::from(up) - i16::from(corner);
    let (to_left, to_up, to_corner) =
        ((estimate - i16::from(left)).abs(), (estimate - i16::from(up)).abs(), (estimate - i16::from(corner)).abs());
    if to_left <= to_up && to_left <= to_corner {
        left
    } else if to_up <= to_corner {
        up
    } else {
        corner
    }
}

fn chunk(bytes: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) -> Result<(), String> {
    let length = u32::try_from(data.len()).ok().filter(|length| *length <= 0x7fff_ffff).ok_or("a PNG chunk is too long")?;
    bytes.extend_from_slice(&length.to_be_bytes());
    bytes.extend_from_slice(kind);
    bytes.extend_from_slice(data);
    let crc = crc32(crc32(0xffff_ffff, kind), data) ^ 0xffff_ffff;
    bytes.extend_from_slice(&crc.to_be_bytes());
    Ok(())
}

/// PNG's CRC-32 (ISO 3309), carried across calls: start at all ones, finish by inverting.
fn crc32(mut crc: u32, data: &[u8]) -> u32 {
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { 0xedb8_8320 ^ (crc >> 1) } else { crc >> 1 };
        }
    }
    crc
}

/// A layer's cut in whole pixels, `[x0, y0, x1, y1)`, rounded as the player rounds it (`layerCropRect`,
/// src/anime25drig/webglRuntime.ts): the corner and the size each to the nearest pixel, at least one pixel wide; then
/// held to the image.
pub(crate) fn cut(share: [f64; 4], width: u32, height: u32) -> [u32; 4] {
    let [x, y, w, h] = share;
    let pixels = |value: f64, edge: u32| (value * f64::from(edge)).round();
    let x0 = pixels(x, width).max(0.0);
    let y0 = pixels(y, height).max(0.0);
    let x1 = x0 + pixels(w, width).max(1.0);
    let y1 = y0 + pixels(h, height).max(1.0);
    let held = |value: f64, edge: u32| value.min(f64::from(edge)) as u32;
    [held(x0, width), held(y0, height), held(x1, width), held(y1, height)]
}

pub(crate) fn overlaps(a: [u32; 4], b: [u32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}
