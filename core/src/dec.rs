use crate::{DVec3, Mescher, Result, invalid};
use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use sprs::{CsMat, TriMat};

pub type Matrix = CsMat<f64>;

/// Matrix-vector product for a CSR matrix and a compatible column vector.
pub fn apply(a: &Matrix, x: &[f64]) -> Vec<f64> {
    assert!(a.is_csr() && x.len() == a.cols());
    a.outer_iterator()
        .map(|row| row.iter().map(|(j, v)| v * x[j]).sum())
        .collect()
}

pub(crate) fn adjoint(a: &Matrix, x: &[f64]) -> Vec<f64> {
    let mut y = vec![0.; a.cols()];
    for (row, &value) in a.outer_iterator().zip(x) {
        for (j, &w) in row.iter() {
            y[j] += w * value
        }
    }
    y
}
fn times(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(a, b)| a * b).collect()
}

fn derivative(m: &Mescher) -> Matrix {
    let mut d = TriMat::new((m.faces.len(), m.edges.len()));
    for (i, row) in m.boundary.iter().enumerate() {
        for &(j, s) in row {
            d.add_triplet(i, j, s)
        }
    }
    d.to_csr()
}

// Choose one gauge per connected component. A boundary edge makes the
// corresponding dual component full rank in the projection problem.
fn gauges(incidence: &Matrix) -> Vec<bool> {
    let n = incidence.cols();
    let mut neighbors = vec![Vec::new(); n];
    let mut boundary = vec![false; n];
    for row in incidence.outer_iterator() {
        match *row.indices() {
            [i] => boundary[i] = true,
            [i, j] => {
                neighbors[i].push(j);
                neighbors[j].push(i);
            }
            _ => unreachable!("invalid incidence"),
        }
    }
    let mut pins = vec![false; n];
    let mut seen = vec![false; n];
    for i in 0..n {
        if seen[i] {
            continue;
        }
        let mut stack = vec![i];
        let mut closed = true;
        while let Some(j) = stack.pop() {
            if std::mem::replace(&mut seen[j], true) {
                continue;
            }
            closed &= !boundary[j];
            stack.extend(&neighbors[j]);
        }
        pins[i] = closed;
    }
    pins
}

fn solve(a: &Matrix, mut b: Vec<f64>, pins: &[bool]) -> Result<Vec<f64>> {
    let n = b.len();
    let mut system = Vec::with_capacity(a.nnz());
    for (&v, (i, j)) in a.iter() {
        if !pins[i] && !pins[j] {
            system.push(Triplet::new(i, j, v))
        }
    }
    for (i, &pin) in pins.iter().enumerate() {
        if pin {
            system.push(Triplet::new(i, i, 1.));
            b[i] = 0.;
        }
    }
    if system
        .iter()
        .map(|t| &t.val)
        .chain(&b)
        .any(|v| !v.is_finite())
    {
        return Err(invalid("non-finite linear system"));
    }
    let factor = SparseColMat::<usize, f64>::try_new_from_triplets(n, n, &system)
        .map_err(|_| invalid("invalid sparse system"))?
        .sp_cholesky(faer::Side::Lower)
        .map_err(|_| invalid("singular sparse system"))?;
    let x = factor.solve(faer::Col::from_fn(n, |i| b[i]));
    let x: Vec<f64> = x.iter().copied().collect();
    if x.iter().any(|v| !v.is_finite()) {
        return Err(invalid("non-finite solution"));
    }
    Ok(x)
}

pub(crate) fn project_closed(m: &mut Mescher) -> Result<()> {
    // Eliminate the identity block in Eq. 4. D D^T lambda = D zeta'.
    let d = derivative(m);
    let dt = d.transpose_view().to_csr();
    let lambda = solve(&(&d * &dt), apply(&d, &m.zeta), &gauges(&dt))?;
    for (v, c) in m.zeta.iter_mut().zip(apply(&dt, &lambda)) {
        *v -= c
    }
    Ok(())
}

#[derive(Debug)]
pub struct Hodge {
    pub potential: Vec<f64>,
    pub omega: Vec<f64>,
}
impl Hodge {
    pub fn norm(&self) -> f64 {
        self.omega.iter().map(|v| v * v).sum::<f64>().sqrt()
    }
    pub fn possible(&self, epsilon: f64) -> bool {
        self.norm() < epsilon
    }
}

/// Operators for one fixed metric. Rebuild these after editing geometry.
pub struct Operators {
    pub d01: Matrix,
    pub d12: Matrix,
    pub star0: Vec<f64>,
    pub star1: Vec<f64>,
    pub star2: Vec<f64>,
    pub areas: Vec<f64>,
    pub angles: Vec<[f64; 3]>,
    pub normals: Vec<DVec3>,
    pub gradients: [Matrix; 3],
    pub stiffness: Matrix,
    pub(crate) pins: Vec<bool>,
    pub mean_edge: f64,
}

impl Mescher {
    pub fn operators(&self) -> Operators {
        let (v, e, f) = (self.xy.len(), self.edges.len(), self.faces.len());
        let mut d = TriMat::new((e, v));
        let mut mean_edge = 0.;
        for (i, &[a, b]) in self.edges.iter().enumerate() {
            d.add_triplet(i, a, -1.);
            d.add_triplet(i, b, 1.);
            mean_edge += (self.xy[a] - self.xy[b]).extend(self.zeta[i]).length() / e as f64;
        }
        let d01 = d.to_csr();
        let mut star0 = vec![0.; v];
        let mut star1 = vec![0.; e];
        let mut areas = Vec::with_capacity(f);
        let mut angles = vec![[0.; 3]; f];
        let mut normals = Vec::with_capacity(f);
        let mut g = std::array::from_fn::<_, 3, _>(|_| TriMat::new((f, v)));
        for (i, face) in self.faces.iter().enumerate() {
            let p = self.local(i);
            // Sections 3.4 and 4.1 specify ordering and depth-derived normals,
            // without an explicit normal formula. Use the oriented local cross product.
            let cross = (p[1] - p[0]).cross(p[2] - p[0]);
            let twice = cross.length();
            let n = cross / twice;
            normals.push(n);
            areas.push(twice * 0.5);
            for k in 0..3 {
                let a = p[(k + 1) % 3] - p[k];
                let b = p[(k + 2) % 3] - p[k];
                angles[i][k] = twice.atan2(a.dot(b));
                star0[face[k]] += twice / 6.;
                star1[self.boundary[i][(k + 1) % 3].0] += 0.5 * a.dot(b) / twice;
                let grad = n.cross(b - a) / twice;
                for (axis, mat) in g.iter_mut().enumerate() {
                    mat.add_triplet(i, face[k], grad[axis])
                }
            }
        }
        let mut weighted = d01.clone();
        for (mut row, w) in weighted.outer_iterator_mut().zip(&star1) {
            for (_, v) in row.iter_mut() {
                *v *= w
            }
        }
        let stiffness = &d01.transpose_view().to_csr() * &weighted;
        Operators {
            pins: gauges(&d01),
            d01,
            d12: derivative(self),
            star0,
            star1,
            star2: areas.iter().map(|a| 1. / a).collect(),
            areas,
            angles,
            normals,
            gradients: g.map(|a| a.to_csr()),
            stiffness,
            mean_edge,
        }
    }
    pub fn hodge(&self) -> Result<Hodge> {
        self.operators().decompose(&self.zeta)
    }
}

impl Operators {
    pub(crate) fn poisson(&self, rhs: Vec<f64>) -> Result<Vec<f64>> {
        solve(&self.stiffness, rhs, &self.pins)
    }
    pub fn decompose(&self, zeta: &[f64]) -> Result<Hodge> {
        if zeta.len() != self.star1.len() {
            return Err(invalid("wrong edge count"));
        }
        let potential = self.poisson(adjoint(&self.d01, &times(&self.star1, zeta)))?;
        let omega = zeta
            .iter()
            .zip(apply(&self.d01, &potential))
            .map(|(z, d)| z - d)
            .collect();
        Ok(Hodge { potential, omega })
    }
    pub fn delta0(&self, x: &[f64]) -> Vec<f64> {
        apply(&self.stiffness, x)
            .into_iter()
            .zip(&self.star0)
            .map(|(v, m)| v / m)
            .collect()
    }
    /// Apply the Hodge Laplacian. A zero cotangent has no reciprocal.
    pub fn delta1(&self, x: &[f64]) -> Result<Vec<f64>> {
        if x.len() != self.star1.len() {
            return Err(invalid("wrong edge count"));
        }
        let curl = times(&self.star2, &apply(&self.d12, x));
        let mut div = adjoint(&self.d01, &times(&self.star1, x));
        for (v, m) in div.iter_mut().zip(&self.star0) {
            *v /= m
        }
        let mut out = apply(&self.d01, &div);
        if curl.iter().any(|v| v.abs() > 1e-12) {
            for ((v, c), w) in out
                .iter_mut()
                .zip(adjoint(&self.d12, &curl))
                .zip(&self.star1)
            {
                if w.abs() <= f64::EPSILON {
                    return Err(invalid("singular edge Hodge star"));
                }
                *v += c / w;
            }
        }
        Ok(out)
    }
    /// Implicit Euler in symmetric mass-multiplied form.
    pub fn diffuse(&self, x: &[f64], t: f64) -> Result<Vec<f64>> {
        if t < 0. || !t.is_finite() || x.len() != self.star0.len() {
            return Err(invalid("invalid time or scalar count"));
        }
        let mut system = self.stiffness.clone();
        for (i, mut row) in system.outer_iterator_mut().enumerate() {
            for (_, v) in row.iter_mut() {
                *v *= t
            }
            *row.get_mut(i).expect("stiffness diagonal") += self.star0[i];
        }
        solve(&system, times(&self.star0, x), &vec![false; x.len()])
    }
}
