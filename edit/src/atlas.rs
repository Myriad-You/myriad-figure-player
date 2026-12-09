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

/// One encoding, fixed: the same pixels always make the same bytes under this crate's pinned `png`.
pub(crate) fn write(atlas: &Atlas) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, atlas.width, atlas.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Balanced);
    encoder.set_filter(png::Filter::Adaptive);
    let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
    writer.write_image_data(&atlas.pixels).map_err(|error| error.to_string())?;
    writer.finish().map_err(|error| error.to_string())?;
    Ok(bytes)
}

/// A layer's cut in whole pixels, `[x0, y0, x1, y1)`: the corners rounded as the player rounds them (§7), held to
/// the image.
pub(crate) fn cut(share: [f64; 4], width: u32, height: u32) -> [u32; 4] {
    let [x, y, w, h] = share;
    let along = |value: f64, edge: u32| (value * f64::from(edge)).round().clamp(0.0, f64::from(edge)) as u32;
    [along(x, width), along(y, height), along(x + w, width), along(y + h, height)]
}

pub(crate) fn overlaps(a: [u32; 4], b: [u32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}
