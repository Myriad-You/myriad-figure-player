//! A texture the modelled arm wears, made on the CPU at bind and uploaded by the renderer when it
//! first draws it (`Arm3DView.picture`, `arm3DTexture`, `createBodyTexture`).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(1);

/// RGBA8, straight unless `premultiplied`; with mipmaps (`LINEAR_MIPMAP_LINEAR`) or without
/// (`LINEAR`); repeating round u (a sleeve's ring) or clamped.
#[derive(Debug, Clone)]
pub struct Tex {
    pub id: u64,
    pub pixels: Arc<Vec<u8>>,
    pub width: u32,
    pub height: u32,
    pub mip: bool,
    pub repeat_u: bool,
    pub premultiplied: bool,
}

impl PartialEq for Tex {
    fn eq(&self, other: &Tex) -> bool {
        self.id == other.id
    }
}

impl Tex {
    /// `picture`: straight colour, mipmapped or not.
    pub(crate) fn new(pixels: Vec<u8>, width: usize, height: usize, mip: bool) -> Tex {
        Tex { id: NEXT.fetch_add(1, Ordering::Relaxed), pixels: Arc::new(pixels), width: width as u32, height: height as u32, mip, repeat_u: false, premultiplied: false }
    }

    /// A baked sleeve: mipmapped, repeating round its ring.
    pub(crate) fn sleeve(pixels: Vec<u8>, width: usize, height: usize) -> Tex {
        Tex { repeat_u: true, ..Tex::new(pixels, width, height, true) }
    }

    /// `createBodyTexture`: premultiplied as the atlas is, no mipmaps.
    pub(crate) fn body(straight: &[u8], width: usize, height: usize) -> Tex {
        let pixels = straight
            .chunks(4)
            .flat_map(|p| {
                let a = p[3] as f64;
                let c = |v: u8| (v as f64 * a / 255.0 + 0.5).floor() as u8;
                [c(p[0]), c(p[1]), c(p[2]), p[3]]
            })
            .collect();
        Tex { premultiplied: true, ..Tex::new(pixels, width, height, false) }
    }
}
