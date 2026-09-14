//! The library the viewer opens with: twelve plates it draws itself.
//!
//! A photo viewer with no photos in it is a poor demonstration, and a photo
//! viewer that ships photographs is a licensing question, a megabyte of
//! repository, and a golden test that depends on someone's holiday. So the
//! plates are generated: each is a small composition — a sky over a horizon,
//! ridgelines receding into haze, a bloom of light off centre — drawn per
//! pixel into an uncompressed BMP, at photo-like aspect ratios.
//!
//! Two details that are easy to get wrong and obvious once wrong. **Distances
//! are corrected for aspect**, or the sun in a 3:2 plate is an ellipse.
//! **Every pixel is dithered** by half a level before it is quantized to
//! eight bits, or a ramp that crosses 500 pixels while its colour moves forty
//! levels shows twelve visible steps.
//!
//! BMP because it needs no encoder and lumina decodes it. The cost is honest:
//! these are three bytes a pixel where a JPEG would be a tenth of that, which
//! is why the plates are a few hundred kilopixels rather than the twelve
//! megapixels a phone produces. What the app opens from disk is compressed;
//! what it generates for itself is not, and is sized accordingly.

use std::sync::Arc;

// =============================================================================
// Colour
// =============================================================================

/// A colour held in floating point, 0-255 per channel, so a chain of blends
/// rounds once at the end rather than at every step.
#[derive(Clone, Copy)]
struct Rgb(f32, f32, f32);

impl Rgb {
    const fn new(r: f32, g: f32, b: f32) -> Self {
        Self(r, g, b)
    }
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    Rgb(
        a.0 + (b.0 - a.0) * t,
        a.1 + (b.1 - a.1) * t,
        a.2 + (b.2 - a.2) * t,
    )
}

/// Hermite interpolation between two edges — the soft edge everything here
/// is built from.
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 {
        return if x < edge0 { 0.0 } else { 1.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Three colours in a palette: the dark end, the chromatic middle, and the
/// light end. Every plate reads its whole range out of these, which is what
/// keeps twelve independently-drawn images looking like one set.
struct Palette {
    deep: Rgb,
    mid: Rgb,
    light: Rgb,
}

/// Dusk: plum through coral to a sand-coloured horizon.
const WARM: Palette = Palette {
    deep: Rgb::new(38.0, 32.0, 64.0),
    mid: Rgb::new(190.0, 96.0, 92.0),
    light: Rgb::new(246.0, 202.0, 146.0),
};

/// Cold water: deep navy through teal to a pale mint.
const COOL: Palette = Palette {
    deep: Rgb::new(16.0, 38.0, 60.0),
    mid: Rgb::new(56.0, 128.0, 140.0),
    light: Rgb::new(206.0, 232.0, 224.0),
};

impl Palette {
    /// The palette as a single ramp: `deep` at 0, `mid` at the middle,
    /// `light` at 1.
    fn ramp(&self, t: f32) -> Rgb {
        let t = t.clamp(0.0, 1.0);
        if t < 0.5 {
            mix(self.deep, self.mid, t * 2.0)
        } else {
            mix(self.mid, self.light, (t - 0.5) * 2.0)
        }
    }
}

// =============================================================================
// Plates
// =============================================================================

/// Which composition a plate draws. Each takes the palette, a point in
/// `0..1` on both axes, and the aspect ratio for correcting horizontal
/// distances.
#[derive(Clone, Copy)]
enum Plate {
    /// A sky ramp with a low sun, its glow bleeding into the ramp.
    Dusk,
    /// Three ridgelines receding, each hazier than the one in front.
    Ridge,
    /// A horizon high in the frame, with the sky reflected and banded below.
    Tide,
    /// A single soft field of light off centre.
    Bloom,
    /// Two fields of different colour overlapping.
    Drift,
    /// Horizontal bands of uneven height in a narrow part of the ramp.
    Strata,
}

impl Plate {
    fn sample(self, p: &Palette, u: f32, v: f32, aspect: f32) -> Rgb {
        match self {
            Plate::Dusk => {
                let sky = p.ramp(smoothstep(0.0, 1.0, v));
                let d = radius(u - 0.66, v - 0.72, aspect);
                let disc = 1.0 - smoothstep(0.048, 0.056, d);
                let glow = (1.0 - smoothstep(0.0, 0.45, d)).powi(3) * 0.6;
                mix(mix(sky, p.light, glow), Rgb::new(253.0, 246.0, 230.0), disc)
            }
            Plate::Ridge => {
                // Farthest first, so nearer ridges paint over: each crest is
                // lower in the frame, darker, and less mixed into the sky.
                let mut c = p.ramp(v * 0.85);
                for (i, (base, slope)) in [(0.52, 0.12), (0.64, -0.07), (0.78, 0.05)]
                    .into_iter()
                    .enumerate()
                {
                    let crest = base + slope * u + 0.018 * (u * 9.0 + i as f32 * 2.0).sin();
                    let haze = 0.50 - 0.21 * i as f32;
                    let layer = mix(p.deep, p.ramp(crest), haze);
                    c = mix(c, layer, smoothstep(crest - 0.004, crest + 0.004, v));
                }
                c
            }
            Plate::Tide => {
                const HORIZON: f32 = 0.40;
                let sky = p.ramp(v / HORIZON);
                let depth = ((v - HORIZON) / (1.0 - HORIZON)).clamp(0.0, 1.0);

                // The water is the sky folded back on itself and dimmed.
                // Dimming scales the channels rather than mixing toward the
                // dark end of the ramp: a reflection loses light, not hue,
                // and mixing toward a violet deep turns a warm sky to mud.
                let reflected = p.ramp(1.0 - depth * 0.75);
                let lost = 0.74 - 0.30 * depth;
                let mut water = Rgb(reflected.0 * lost, reflected.1 * lost, reflected.2 * lost);
                // The glitter path. Phase advances with the square root of
                // depth, so the bands crowd together at the horizon and open
                // out toward the viewer, which is what perspective does to
                // an evenly-rippled surface.
                let ripple = 0.5 + 0.5 * (depth.sqrt() * 46.0).sin();
                water = mix(water, p.light, ripple * 0.16 * (1.0 - depth).powi(2));

                let c = mix(sky, water, smoothstep(HORIZON - 0.006, HORIZON + 0.006, v));
                // The horizon itself carries the last of the light.
                let glow = (1.0 - smoothstep(0.0, 0.11, (v - HORIZON).abs())).powi(2);
                mix(c, p.light, glow * 0.22)
            }
            Plate::Bloom => {
                let d = radius(u - 0.38, v - 0.44, aspect) / 0.72;
                let ground = p.ramp(0.18 + v * 0.45);
                mix(ground, p.light, (1.0 - smoothstep(0.0, 1.0, d)).powi(2))
            }
            Plate::Drift => {
                let a = (1.0 - smoothstep(0.0, 0.62, radius(u - 0.28, v - 0.34, aspect))).powi(2);
                let b = (1.0 - smoothstep(0.0, 0.70, radius(u - 0.74, v - 0.68, aspect))).powi(2);
                // A ground that climbs the ramp rather than sitting at its
                // dark end, so the two fields read as light on colour rather
                // than as stains on a dark plate.
                let ground = p.ramp(0.12 + v * 0.40);
                mix(mix(ground, p.mid, a * 0.8), p.light, b * 0.72)
            }
            Plate::Strata => {
                // Uneven band heights: an even split reads as a test chart.
                const EDGES: [f32; 8] = [0.0, 0.13, 0.21, 0.44, 0.52, 0.71, 0.86, 1.0];
                let band = EDGES.iter().rposition(|&e| v >= e).unwrap_or(0).min(6);
                let t = 0.22 + 0.62 * (band as f32 / 6.0);
                // A shallow horizontal ramp inside each band keeps the flat
                // areas from looking printed.
                mix(p.ramp(t), p.ramp(t + 0.08), u * 0.5)
            }
        }
    }
}

/// Distance from a point, with the horizontal axis scaled by the aspect
/// ratio so a circle in `0..1` space is a circle on screen.
fn radius(du: f32, dv: f32, aspect: f32) -> f32 {
    ((du * aspect).powi(2) + dv.powi(2)).sqrt()
}

// =============================================================================
// The library
// =============================================================================

/// One plate: what to draw it with, and how big.
struct Spec {
    name: &'static str,
    plate: Plate,
    warm: bool,
    width: u32,
    height: u32,
}

/// Twelve plates across six compositions and two palettes, at aspect ratios
/// a camera produces — 3:2 and 2:3, 16:9, 4:3 and 3:4, 4:5, and square.
const SPECS: &[Spec] = &[
    Spec {
        name: "Ember",
        plate: Plate::Dusk,
        warm: true,
        width: 840,
        height: 560,
    },
    Spec {
        name: "Frost",
        plate: Plate::Dusk,
        warm: false,
        width: 560,
        height: 840,
    },
    Spec {
        name: "Ridgeline",
        plate: Plate::Ridge,
        warm: true,
        width: 880,
        height: 550,
    },
    Spec {
        name: "Escarpment",
        plate: Plate::Ridge,
        warm: false,
        width: 680,
        height: 680,
    },
    Spec {
        name: "Tideline",
        plate: Plate::Tide,
        warm: false,
        width: 896,
        height: 504,
    },
    Spec {
        name: "Shoal",
        plate: Plate::Tide,
        warm: true,
        width: 600,
        height: 750,
    },
    Spec {
        name: "Bloom",
        plate: Plate::Bloom,
        warm: true,
        width: 700,
        height: 700,
    },
    Spec {
        name: "Halo",
        plate: Plate::Bloom,
        warm: false,
        width: 800,
        height: 600,
    },
    Spec {
        name: "Drift",
        plate: Plate::Drift,
        warm: false,
        width: 896,
        height: 504,
    },
    Spec {
        name: "Current",
        plate: Plate::Drift,
        warm: true,
        width: 600,
        height: 800,
    },
    Spec {
        name: "Strata",
        plate: Plate::Strata,
        warm: true,
        width: 720,
        height: 720,
    },
    Spec {
        name: "Seam",
        plate: Plate::Strata,
        warm: false,
        width: 840,
        height: 560,
    },
    // One plate larger than any window it will be shown in. Without it every
    // sample fits inside the detail pane, so the pane only ever enlarges
    // them, "100%" is never a zoom *in*, and the decode ladder never climbs a
    // rung between fitting and zooming — the behaviour that makes the detail
    // pane rebuild on zoom would ship undemonstrated. It costs eleven
    // megabytes of the seventeen the rest come to, which is the price of an
    // uncompressed format and the reason there is one of it.
    Spec {
        name: "Meridian",
        plate: Plate::Ridge,
        warm: false,
        width: 2400,
        height: 1600,
    },
];

/// Draws every plate. Called once when the viewer starts; the bytes then
/// live as long as the library does.
///
/// Sizes are deliberately not returned: the library reads them back out of
/// the encoded bytes with `lumina::image_dimensions`, the same way it reads
/// them from a file, so the plates go through the path a photograph does
/// rather than being trusted to describe themselves.
pub fn library() -> Vec<(&'static str, Arc<[u8]>)> {
    SPECS
        .iter()
        .map(|spec| {
            let palette = if spec.warm { &WARM } else { &COOL };
            let aspect = spec.width as f32 / spec.height as f32;
            let bytes = bmp(spec.width, spec.height, |u, v| {
                spec.plate.sample(palette, u, v, aspect)
            });
            (spec.name, bytes.into())
        })
        .collect()
}

// =============================================================================
// BMP
// =============================================================================

/// A 4x4 ordered dither, scaled to plus or minus half a quantization level.
/// Every plate is a smooth ramp, and a smooth ramp quantized to eight bits
/// without this shows its steps as bands across the whole frame.
const BAYER: [[f32; 4]; 4] = [
    [0.0, 8.0, 2.0, 10.0],
    [12.0, 4.0, 14.0, 6.0],
    [3.0, 11.0, 1.0, 9.0],
    [15.0, 7.0, 13.0, 5.0],
];

/// An uncompressed 24-bit BMP of `shade` sampled over `0..1` on both axes.
fn bmp(width: u32, height: u32, shade: impl Fn(f32, f32) -> Rgb) -> Vec<u8> {
    // Rows are bottom-up, BGR-ordered, and padded to a 4-byte boundary.
    let row_stride = (width as usize * 3).div_ceil(4) * 4;
    let pixel_bytes = row_stride * height as usize;
    let header_bytes = 14 + 40;

    let mut out = Vec::with_capacity(header_bytes + pixel_bytes);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((header_bytes + pixel_bytes) as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // reserved
    out.extend_from_slice(&(header_bytes as u32).to_le_bytes()); // pixel offset
    out.extend_from_slice(&40u32.to_le_bytes()); // DIB header size
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&24u16.to_le_bytes()); // bits per pixel
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB, no compression
    out.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 16]); // resolution, palette counts

    let (fw, fh) = (width as f32, height as f32);
    for row in 0..height {
        let y = height - 1 - row; // bottom-up
        let v = (y as f32 + 0.5) / fh;
        let bias = BAYER[(y % 4) as usize];
        let mut written = 0;
        for x in 0..width {
            let u = (x as f32 + 0.5) / fw;
            let c = shade(u, v);
            let d = (bias[(x % 4) as usize] + 0.5) / 16.0 - 0.5;
            out.extend_from_slice(&[quantize(c.2 + d), quantize(c.1 + d), quantize(c.0 + d)]);
            written += 3;
        }
        out.resize(out.len() + (row_stride - written), 0);
    }
    out
}

fn quantize(channel: f32) -> u8 {
    channel.round().clamp(0.0, 255.0) as u8
}
