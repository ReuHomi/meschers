//! Painter's algorithm with local face shading and optional interpolated vertex data.
use crate::{DVec2, DVec3, Mescher, Result, invalid};
use std::{fmt::Write as _, io::Write};

pub const KEY: DVec3 = DVec3::new(-0.72, 0.78, 0.55);
const PAPER: [u8; 3] = [16, 20, 37];

/// Light a constant face normal or interpolate the three vertex normals.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Shading {
    #[default]
    Flat,
    Smooth,
}

fn shade(n: DVec3, light: DVec3) -> (DVec3, f64) {
    let diffuse = n.dot(light).max(0.);
    let spec = n
        .dot((light + DVec3::Z).normalize_or_zero())
        .max(0.)
        .powi(35);
    let ambient = DVec3::new(41., 43., 107.) + DVec3::new(19., 22., 19.) * (n.y + 1.);
    let fill = DVec3::new(0., 40., 52.) * n.x.max(0.);
    let base = ambient + fill + DVec3::new(180., 141., 79.) * diffuse + DVec3::splat(48. * spec);
    (base, 0.78 + 0.22 * diffuse)
}

pub struct View<'a> {
    pub size: u32,
    pub light: DVec3,
    /// Normalized vertex values in `[0, 1]`.
    pub field: Option<&'a [f64]>,
    pub wire: bool,
}
impl Default for View<'_> {
    fn default() -> Self {
        Self {
            size: 900,
            light: KEY,
            field: None,
            wire: false,
        }
    }
}

pub fn normalize(values: &[f64]) -> Vec<f64> {
    let max = values.iter().copied().fold(0., f64::max);
    values
        .iter()
        .map(|v| {
            if max > 0. {
                (v / max).clamp(0., 1.)
            } else {
                0.
            }
        })
        .collect()
}

fn palette(x: f64) -> DVec3 {
    let ramp = [
        [32., 30., 97.],
        [66., 73., 197.],
        [18., 164., 202.],
        [80., 219., 181.],
        [247., 235., 119.],
        [255., 134., 69.],
        [245., 54., 98.],
    ];
    let t = x.clamp(0., 1.) * 6.;
    let i = (t as usize).min(5);
    DVec3::from(ramp[i]).lerp(ramp[i + 1].into(), t - i as f64)
}

// Fit the mesh in the center of a square image. The y axis points down.
fn screen(m: &Mescher, width: f64) -> impl Fn(DVec2) -> DVec2 {
    let lo = m.xy.iter().copied().fold(DVec2::INFINITY, DVec2::min);
    let hi = m.xy.iter().copied().fold(DVec2::NEG_INFINITY, DVec2::max);
    let scale = 0.84 * width / (hi - lo).max_element();
    move |p| (p - (lo + hi) * 0.5) * DVec2::new(scale, -scale) + DVec2::splat(width * 0.5)
}

struct Triangle {
    p: [DVec2; 3],
    flat: (DVec3, f64),
    normals: Option<[DVec3; 3]>,
    light: DVec3,
    scalar: Option<DVec3>,
}
impl Triangle {
    fn color(&self, w: DVec3) -> [u8; 3] {
        let (base, brightness) = self
            .normals
            .and_then(|[a, b, c]| {
                (a * w.x + b * w.y + c * w.z)
                    .try_normalize()
                    .map(|n| shade(n, self.light))
            })
            .unwrap_or(self.flat);
        let c = match self.scalar {
            Some(s) => palette(s.dot(w)) * brightness,
            None => base,
        };
        c.to_array().map(|v| v.round() as u8)
    }
}

impl View<'_> {
    fn prepare(&self, m: &Mescher, width: f64, shading: Shading) -> Result<Vec<Triangle>> {
        if !(16..=4096).contains(&self.size) {
            return Err(invalid("size must be in 16..=4096"));
        }
        if self
            .field
            .is_some_and(|s| s.len() != m.xy.len() || s.iter().any(|v| !v.is_finite()))
        {
            return Err(invalid("invalid scalar field"));
        }
        let light = self
            .light
            .try_normalize()
            .ok_or_else(|| invalid("invalid light direction"))?;
        let screen = screen(m, width);
        // Only local geometry is needed here. Avoid assembling sparse matrices
        // on the render path. The raw cross product gives twice the face area.
        let mut sums = (shading == Shading::Smooth).then(|| vec![DVec3::ZERO; m.xy.len()]);
        let normals: Vec<_> = m
            .faces
            .iter()
            .enumerate()
            .map(|(i, face)| {
                let [a, b, c] = m.local(i);
                let cross = (b - a).cross(c - a);
                if let Some(vertices) = &mut sums {
                    for &v in face {
                        vertices[v] += cross
                    }
                }
                cross / cross.length()
            })
            .collect();
        if let Some(vertices) = &mut sums {
            for n in vertices {
                *n = n.normalize_or_zero()
            }
        }
        let order = m.dag.sort_by(|i| normals[i].z > 0.)?;
        let mut triangles = vec![];
        for i in order {
            let n = normals[i];
            if n.z.abs() < 1e-14 {
                continue;
            }
            let f = m.faces[i];
            triangles.push(Triangle {
                p: f.map(|v| screen(m.xy[v])),
                flat: shade(n, light),
                light,
                normals: sums
                    .as_ref()
                    .map(|s| f.map(|v| if s[v] == DVec3::ZERO { n } else { s[v] })),
                scalar: self.field.map(|s| f.map(|v| s[v]).into()),
            });
        }
        Ok(triangles)
    }

    /// Vertex positions in output pixels, to draw over an image of this view.
    pub fn positions(&self, m: &Mescher) -> Vec<DVec2> {
        m.xy.iter()
            .copied()
            .map(screen(m, self.size as f64))
            .collect()
    }

    /// Rasterize with four coverage samples per output pixel.
    pub fn png(&self, m: &Mescher, out: impl Write) -> Result<()> {
        self.png_with_shading(m, Shading::Flat, out)
    }
    pub fn png_with_shading(&self, m: &Mescher, shading: Shading, out: impl Write) -> Result<()> {
        let data = self.rgb(m, shading)?;
        let mut encoder = png::Encoder::new(out, self.size, self.size);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&data)?;
        writer.finish()?;
        Ok(())
    }
    /// The pixels of the PNG as rows of 8-bit RGB triples.
    pub fn rgb(&self, m: &Mescher, shading: Shading) -> Result<Vec<u8>> {
        let width = self.size as usize * 2;
        let triangles = self.prepare(m, width as f64, shading)?;
        let mut pixels = vec![PAPER; width * width];
        for tri in triangles {
            let [a, b, c] = tri.p;
            let det = (b - a).perp_dot(c - a);
            if det.abs() < 1e-12 {
                continue;
            }
            let lo = a.min(b).min(c).floor().as_uvec2();
            let hi = a.max(b).max(c).ceil().as_uvec2();
            let altitude = DVec3::new((b - c).length(), (c - a).length(), (a - b).length()).recip()
                * det.abs();
            for y in lo.y..hi.y {
                for x in lo.x..hi.x {
                    let p = DVec2::new(x as f64 + 0.5, y as f64 + 0.5) - a;
                    let v = p.perp_dot(c - a) / det;
                    let w = (b - a).perp_dot(p) / det;
                    let bary = DVec3::new(1. - v - w, v, w);
                    if bary.min_element() >= -1e-10 {
                        let color = if self.wire && (bary * altitude).min_element() < 1.1 {
                            PAPER
                        } else {
                            tri.color(bary)
                        };
                        pixels[y as usize * width + x as usize] = color;
                    }
                }
            }
        }
        let mut data = Vec::with_capacity(width * width / 4 * 3);
        for y in (0..width).step_by(2) {
            for x in (0..width).step_by(2) {
                let i = y * width + x;
                for k in [0, 1, 2] {
                    let sum: u16 = [i, i + 1, i + width, i + width + 1]
                        .map(|j| pixels[j][k] as u16)
                        .iter()
                        .sum();
                    data.push(((sum + 2) / 4) as u8)
                }
            }
        }
        Ok(data)
    }

    /// Vector export uses one scalar sample per triangle at its centroid.
    pub fn svg(&self, m: &Mescher) -> Result<String> {
        self.svg_with_shading(m, Shading::Flat)
    }
    pub fn svg_with_shading(&self, m: &Mescher, shading: Shading) -> Result<String> {
        let n = self.size;
        let mut s = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}"><rect width="100%" height="100%" fill="#101425"/>"##
        );
        for tri in self.prepare(m, n as f64, shading)? {
            let [r, g, b] = tri.color(DVec3::splat(1. / 3.));
            let color = format!("#{r:02x}{g:02x}{b:02x}");
            let (stroke, width) = if self.wire {
                ("#101425", 1.)
            } else {
                (color.as_str(), 0.45)
            };
            let [a, b, c] = tri.p.map(|v| format!("{:.5},{:.5}", v.x, v.y));
            writeln!(s,r#"<polygon points="{a} {b} {c}" fill="{color}" stroke="{stroke}" stroke-width="{width}" stroke-linejoin="round"/>"#).unwrap();
        }
        s.push_str("</svg>");
        Ok(s)
    }
}
