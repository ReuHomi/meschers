use crate::{Mescher, Operators, Result, apply, dec::adjoint, invalid};

#[derive(Clone, Copy, Debug)]
pub enum Smooth {
    Screen,
    Depth,
    Both,
}

impl Mescher {
    // Section 4.4, Eq. (6) labels the RHS as the updated zeta_1, but the
    // parenthesis (H z - z) is an increment. Taken literally, the printed
    // omega_0 + d(H z - z) loses d z at t=0. Following the surrounding text,
    // add the increment to zeta_0, equivalently omega_0 + d H z. The metric
    // and the harmonic representative are fixed throughout this step.
    pub fn smooth(&self, mode: Smooth, t: f64) -> Result<Self> {
        let mut out = self.clone();
        if t == 0. {
            return Ok(out);
        }
        let op = self.operators();
        if matches!(mode, Smooth::Screen | Smooth::Both) {
            for k in 0..2 {
                let axis: Vec<_> = self.xy.iter().map(|p| p[k]).collect();
                for (p, x) in out.xy.iter_mut().zip(op.diffuse(&axis, t)?) {
                    p[k] = x
                }
            }
        }
        if matches!(mode, Smooth::Depth | Smooth::Both) {
            let h = op.decompose(&self.zeta)?;
            let z = op.diffuse(&h.potential, t)?;
            if let Some(chart) = &mut out.charts {
                for (offset, face) in chart.offsets.iter_mut().zip(&self.faces) {
                    let v = face[0];
                    *offset += z[v] - h.potential[v]
                }
            }
            out.zeta = apply(&op.d01, &z)
                .into_iter()
                .zip(h.omega)
                .map(|(a, b)| a + b)
                .collect();
        }
        out.validate()?;
        if let Some(chart) = &out.charts {
            let triangles: Vec<_> = chart
                .offsets
                .iter()
                .enumerate()
                .map(|(i, offset)| {
                    out.local(i).map(|mut p| {
                        p.z += offset;
                        p
                    })
                })
                .collect();
            out.dag = crate::DepthDag::periodic(&triangles, chart.period)?;
        }
        Ok(out)
    }

    pub fn subdivide(&self) -> Result<Self> {
        let mut xy = self.xy.clone();
        let n = xy.len();
        for &[a, b] in &self.edges {
            xy.push((xy[a] + xy[b]) * 0.5)
        }
        let mut faces = vec![];
        let mut depths = vec![];
        for (i, &[a, b, c]) in self.faces.iter().enumerate() {
            let [ab, bc, ca] = self.boundary[i].map(|(e, _)| n + e);
            let [u, v, w] = self.local(i).map(|p| p.z);
            let [r, s, t] = [(u + v) * 0.5, (v + w) * 0.5, (w + u) * 0.5];
            faces.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
            depths.extend([[u, r, t], [r, v, s], [t, s, w], [r, s, t]]);
        }
        let screen: Vec<_> = faces.iter().map(|face| face.map(|v| xy[v])).collect();
        let mut out = Self::project(xy, faces, &depths, self.dag.refine(&screen)?)?;
        if let Some(chart) = &self.charts {
            out.charts = Some(crate::mesh::Charts {
                period: chart.period,
                offsets: depths
                    .iter()
                    .enumerate()
                    .map(|(i, z)| chart.offsets[i / 4] + z[0])
                    .collect(),
            })
        }
        Ok(out)
    }
}

impl Operators {
    pub fn heat(&self, source: usize, t: f64) -> Result<Vec<f64>> {
        let mut delta = vec![0.; self.star0.len()];
        *delta
            .get_mut(source)
            .ok_or_else(|| invalid("source vertex out of bounds"))? = 1.;
        self.diffuse(&delta, t)
    }
    /// Return distances on a connected surface. The source fixes the additive constant.
    pub fn geodesic(&self, source: usize, t: f64) -> Result<Vec<f64>> {
        if t <= 0. || self.pins.iter().filter(|&&p| p).count() != 1 {
            return Err(invalid(
                "geodesics require positive time and a connected surface",
            ));
        }
        let u = self.heat(source, t)?;
        let mut g = self.gradients.each_ref().map(|mat| apply(mat, &u));
        for (i, &area) in self.areas.iter().enumerate() {
            let len = g[0][i].hypot(g[1][i]).hypot(g[2][i]);
            for axis in &mut g {
                axis[i] = if len > 0. {
                    -area * (axis[i] / len)
                } else {
                    0.
                }
            }
        }
        let mut rhs = vec![0.; u.len()];
        for (mat, axis) in self.gradients.iter().zip(g) {
            for (a, b) in rhs.iter_mut().zip(adjoint(mat, &axis)) {
                *a += b
            }
        }
        let mut d = self.poisson(rhs)?;
        let origin = d[source];
        for v in &mut d {
            *v = (*v - origin).max(0.)
        }
        Ok(d)
    }
}
