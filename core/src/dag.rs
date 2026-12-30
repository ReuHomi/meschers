use crate::{DVec2, DVec3, Error, Result, invalid};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Arcs point from the farther triangle to the nearer one.
#[derive(Debug, Clone)]
pub struct DepthDag {
    n: usize,
    arcs: Vec<[usize; 2]>,
}
impl DepthDag {
    pub fn new(n: usize, arcs: Vec<[usize; 2]>) -> Result<Self> {
        if arcs.iter().flatten().any(|&v| v >= n) {
            return Err(invalid("unknown face in depth relation"));
        }
        let dag = Self { n, arcs };
        dag.order()?;
        Ok(dag)
    }
    pub(crate) fn len(&self) -> usize {
        self.n
    }
    pub fn arcs(&self) -> &[[usize; 2]] {
        &self.arcs
    }
    pub fn order(&self) -> Result<Vec<usize>> {
        self.sort_by(|_| false)
    }
    pub(crate) fn sort_by(&self, front: impl Fn(usize) -> bool) -> Result<Vec<usize>> {
        let mut incoming = vec![0; self.n];
        let mut next = vec![vec![]; self.n];
        for &[i, j] in &self.arcs {
            incoming[j] += 1;
            next[i].push(j)
        }
        let mut ready = BinaryHeap::new();
        for (i, &count) in incoming.iter().enumerate() {
            if count == 0 {
                ready.push(Reverse((front(i), i)))
            }
        }
        let mut result = Vec::new();
        while let Some(Reverse((_, i))) = ready.pop() {
            result.push(i);
            for &j in &next[i] {
                incoming[j] -= 1;
                if incoming[j] == 0 {
                    ready.push(Reverse((front(j), j)))
                }
            }
        }
        if result.len() != self.n {
            return Err(Error::Cycle(
                (0..self.n).filter(|&i| incoming[i] > 0).collect(),
            ));
        }
        Ok(result)
    }

    /// Compare the affine depth functions on every vertex of the intersection.
    pub fn from_triangles(triangles: &[[DVec3; 3]]) -> Result<Self> {
        Self::periodic(triangles, None)
    }
    pub(crate) fn periodic(triangles: &[[DVec3; 3]], period: Option<f64>) -> Result<Self> {
        if triangles.iter().flatten().any(|p| !p.is_finite()) {
            return Err(invalid("non-finite triangle"));
        }
        let mut arcs = vec![];
        let mut spans: Vec<_> = triangles
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let [a, b, c] = t.map(|v| v.x);
                (a.min(b).min(c), a.max(b).max(c), i)
            })
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (k, &(_, right, i)) in spans.iter().enumerate() {
            let a = triangles[i];
            for &(left, _, j) in &spans[k + 1..] {
                if left >= right {
                    break;
                }
                let b = triangles[j];
                let polygon = overlap(a.map(DVec3::truncate), b.map(DVec3::truncate));
                // On steep faces, rounding follows the depth range of the
                // triangles, even where the compared depths are near zero.
                let range = a.iter().chain(&b).fold(0f64, |m, p| m.max(p.z.abs()));
                let (mut behind, mut ahead) = (false, false);
                for p in polygon {
                    let x = depth(a, p);
                    let y = depth(b, p);
                    let y = period.map_or(y, |h| y + h * ((x - y) / h).round());
                    let eps = (1e-10 * (1. + x.abs() + y.abs())).max(1e-13 * range);
                    behind |= x < y - eps;
                    ahead |= x > y + eps;
                }
                match (behind, ahead) {
                    (true, true) => return Err(Error::Crossing(i, j)),
                    (true, false) => arcs.push([i, j]),
                    (false, true) => arcs.push([j, i]),
                    _ => {}
                }
            }
        }
        Self::new(triangles.len(), arcs)
    }

    pub(crate) fn refine(&self, triangles: &[[DVec2; 3]]) -> Result<Self> {
        let mut arcs = vec![];
        for &[i, j] in &self.arcs {
            for a in 4 * i..4 * i + 4 {
                for b in 4 * j..4 * j + 4 {
                    if !overlap(triangles[a], triangles[b]).is_empty() {
                        arcs.push([a, b])
                    }
                }
            }
        }
        Self::new(triangles.len(), arcs)
    }
}

fn depth([a, b, c]: [DVec3; 3], p: DVec2) -> f64 {
    let n = (b - a).cross(c - a);
    a.z - n.truncate().dot(p - a.truncate()) / n.z
}

fn area([a, b, c]: [DVec2; 3]) -> f64 {
    (b - a).perp_dot(c - a)
}

// Sutherland-Hodgman clipping. A shared point or edge has zero projected area.
fn overlap(a: [DVec2; 3], b: [DVec2; 3]) -> Vec<DVec2> {
    for k in 0..2 {
        let bounds = |p: [DVec2; 3]| {
            p.iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                    (lo.min(v[k]), hi.max(v[k]))
                })
        };
        let (l, r) = bounds(a);
        let (u, v) = bounds(b);
        if r <= u || v <= l {
            return vec![];
        }
    }
    let orientation = area(b);
    let scale = area(a).abs().min(orientation.abs());
    if scale == 0. {
        return vec![];
    }
    let mut poly = a.to_vec();
    for k in 0..3 {
        let signed = |v: DVec2| area([b[k], b[(k + 1) % 3], v]) * orientation.signum();
        let Some(mut prev) = poly.last().copied() else {
            return vec![];
        };
        let mut clipped = Vec::new();
        for p in poly {
            let (s, t) = (signed(prev), signed(p));
            if (s < 0.) != (t < 0.) {
                clipped.push(prev.lerp(p, s / (s - t)))
            }
            if t >= 0. {
                clipped.push(p)
            }
            prev = p;
        }
        poly = clipped;
    }
    let size: f64 = (2..poly.len())
        .map(|i| area([poly[0], poly[i - 1], poly[i]]).abs())
        .sum();
    if size <= 1e-10 * scale {
        poly.clear()
    }
    poly
}

impl crate::Mescher {
    /// Override visibility between two disjoint face groups only where their
    /// projections overlap. Explicit ordering takes precedence over automatic
    /// chart refresh on subsequent edits. The original remains unchanged.
    pub fn layer(&self, back: &[usize], front: &[usize]) -> Result<Self> {
        use std::collections::BTreeSet;
        let back: BTreeSet<_> = back.iter().copied().collect();
        let front: BTreeSet<_> = front.iter().copied().collect();
        if back.is_empty()
            || front.is_empty()
            || !back.is_disjoint(&front)
            || back.iter().chain(&front).any(|&i| i >= self.faces.len())
        {
            return Err(invalid(
                "face groups must be nonempty, disjoint and in range",
            ));
        }
        let mut arcs: BTreeSet<_> = self.dag.arcs().iter().copied().collect();
        let triangle = |i: usize| self.faces[i].map(|v| self.xy[v]);
        let mut intersects = false;
        for &i in &back {
            for &j in &front {
                if !overlap(triangle(i), triangle(j)).is_empty() {
                    intersects = true;
                    arcs.remove(&[j, i]);
                    arcs.insert([i, j]);
                }
            }
        }
        if !intersects {
            return Err(invalid("face groups do not overlap"));
        }
        let dag = DepthDag::new(self.faces.len(), arcs.into_iter().collect())?;
        let mut edited = self.clone();
        edited.dag = dag;
        edited.charts = None;
        Ok(edited)
    }
}
