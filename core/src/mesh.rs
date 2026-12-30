use crate::{DVec2, DVec3, DepthDag, Result, dec, invalid};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub type Face = [usize; 3];
pub(crate) type Incidence = [(usize, f64); 3];

/// Each edge points from its smaller vertex index to its larger one.
#[derive(Clone, Debug)]
pub struct Mescher {
    pub(crate) xy: Vec<DVec2>,
    pub(crate) edges: Vec<[usize; 2]>,
    pub(crate) faces: Vec<Face>,
    pub(crate) boundary: Vec<Incidence>,
    pub(crate) zeta: Vec<f64>,
    pub(crate) dag: DepthDag,
    pub(crate) charts: Option<Charts>,
}

// Per-face depth origins used only to refresh visibility after edits.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Charts {
    pub offsets: Vec<f64>,
    pub period: Option<f64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    xy: Vec<DVec2>,
    faces: Vec<Face>,
    zeta: Vec<f64>,
    #[serde(default)]
    behind: Vec<[usize; 2]>,
    charts: Option<Charts>,
}

impl Mescher {
    /// Build a mescher from oriented depth changes in any edge order.
    /// Supply each undirected edge once. Reversing endpoints negates depth.
    /// The constructor checks closedness without silently changing user data.
    ///
    /// ```
    /// use mescher::{DVec2, Mescher};
    /// let mesh = Mescher::from_depth_edges(
    ///     vec![DVec2::ZERO, DVec2::X, DVec2::Y],
    ///     vec![[0, 1, 2]],
    ///     &[(2, 0, -3.), (1, 2, 2.), (0, 1, 1.)],
    ///     vec![],
    /// )?;
    /// assert_eq!(mesh.local(0)[2].z, 3.);
    /// # Ok::<(),mescher::Error>(())
    /// ```
    pub fn from_depth_edges(
        xy: Vec<DVec2>,
        faces: Vec<Face>,
        changes: &[(usize, usize, f64)],
        behind: Vec<[usize; 2]>,
    ) -> Result<Self> {
        let mut mesh = Self::topology(xy, faces)?;
        let mut remaining: HashMap<_, _> = mesh
            .edges
            .iter()
            .copied()
            .enumerate()
            .map(|(i, p)| (p, i))
            .collect();
        for &(a, b, dz) in changes {
            let e = remaining
                .remove(&[a.min(b), a.max(b)])
                .ok_or_else(|| invalid("unknown or duplicate depth edge"))?;
            mesh.zeta[e] = if a < b { dz } else { -dz };
        }
        if !remaining.is_empty() {
            return Err(invalid("missing depth edges"));
        }
        mesh.dag = DepthDag::new(mesh.faces.len(), behind)?;
        mesh.validate()?;
        Ok(mesh)
    }
    pub fn xy(&self) -> &[DVec2] {
        &self.xy
    }
    pub fn edges(&self) -> &[[usize; 2]] {
        &self.edges
    }
    pub fn faces(&self) -> &[Face] {
        &self.faces
    }
    pub fn zeta(&self) -> &[f64] {
        &self.zeta
    }
    pub fn dag(&self) -> &DepthDag {
        &self.dag
    }

    pub fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string(&File {
            xy: self.xy.clone(),
            faces: self.faces.clone(),
            zeta: self.zeta.clone(),
            charts: self.charts.clone(),
            behind: self.dag.arcs().to_vec(),
        })?)
    }
    pub fn from_json(input: &str) -> Result<Self> {
        let File {
            xy,
            faces,
            zeta,
            behind,
            charts,
        } = serde_json::from_str(input)?;
        let mut m = Self::topology(xy, faces)?;
        m.zeta = zeta;
        m.charts = charts;
        m.dag = DepthDag::new(m.faces.len(), behind)?;
        m.validate()?;
        Ok(m)
    }

    pub(crate) fn topology(xy: Vec<DVec2>, faces: Vec<Face>) -> Result<Self> {
        if faces.is_empty() || xy.iter().any(|v| !v.is_finite()) {
            return Err(invalid("empty mesh or invalid coordinates"));
        }
        let mut edge_ids = HashMap::new();
        let mut edges = Vec::new();
        let mut boundary = Vec::new();
        let mut links = vec![HashMap::new(); xy.len()];
        let mut unique = HashSet::new();
        for &face in &faces {
            let mut key = face;
            key.sort_unstable();
            if key[2] >= xy.len() || key[0] == key[1] || key[1] == key[2] || !unique.insert(key) {
                return Err(invalid("invalid, repeated or collapsed face"));
            }
            let mut row = [(0, 0.); 3];
            for k in 0..3 {
                let (a, b, c) = (face[k], face[(k + 1) % 3], face[(k + 2) % 3]);
                // A directed link must be a single chain or cycle at each vertex.
                if links[a].insert(b, c).is_some() {
                    return Err(invalid("non-manifold edge or inconsistent winding"));
                }
                let pair = [a.min(b), a.max(b)];
                let id = *edge_ids.entry(pair).or_insert_with(|| {
                    edges.push(pair);
                    edges.len() - 1
                });
                row[k] = (id, if a < b { 1. } else { -1. });
            }
            boundary.push(row);
        }
        for mut link in links {
            let ends: HashSet<_> = link.values().copied().collect();
            let mut vertex = link
                .keys()
                .find(|v| !ends.contains(*v))
                .or_else(|| link.keys().next())
                .copied()
                .ok_or_else(|| invalid("unused vertex"))?;
            while let Some(next) = link.remove(&vertex) {
                vertex = next
            }
            if !link.is_empty() {
                return Err(invalid("disconnected vertex fan"));
            }
        }
        Ok(Self {
            charts: None,
            xy,
            zeta: vec![0.; edges.len()],
            edges,
            boundary,
            dag: DepthDag::new(faces.len(), vec![])?,
            faces,
        })
    }
    pub(crate) fn validate(&self) -> Result<()> {
        if self.charts.as_ref().is_some_and(|c| {
            c.offsets.len() != self.faces.len() || c.period.is_some_and(|p| p <= 0.)
        }) {
            return Err(invalid("invalid depth charts"));
        }
        if self.zeta.len() != self.edges.len()
            || self.zeta.iter().any(|z| !z.is_finite())
            || self.residual() >= self.tolerance(1e-10)
        {
            return Err(invalid("invalid or non-closed depth form"));
        }
        for i in 0..self.faces.len() {
            let [a, b, c] = self.local(i);
            if !(b - a)
                .cross(c - a)
                .try_normalize()
                .is_some_and(|n| n.is_finite())
            {
                return Err(invalid("degenerate local triangle"));
            }
        }
        Ok(())
    }
    // Rounding grows with the depth values. Keep the absolute floor for models
    // of ordinary size and widen it in proportion once depths exceed 1e3.
    pub(crate) fn tolerance(&self, floor: f64) -> f64 {
        let scale = self.zeta.iter().fold(0f64, |m, z| m.max(z.abs()));
        floor * (scale * 1e-3).max(1.)
    }
    pub fn residual(&self) -> f64 {
        self.boundary
            .iter()
            .map(|row| {
                row.iter()
                    .map(|&(e, s)| s * self.zeta[e])
                    .sum::<f64>()
                    .abs()
            })
            .fold(0., f64::max)
    }
    /// Set the first depth to zero. All differences are gauge independent.
    pub fn local(&self, i: usize) -> [DVec3; 3] {
        let [a, b, c] = self.faces[i].map(|v| self.xy[v]);
        let [(e, s), _, (f, t)] = self.boundary[i];
        [
            a.extend(0.),
            b.extend(s * self.zeta[e]),
            c.extend(-t * self.zeta[f]),
        ]
    }

    /// Average incident measurements, then solve the unit-weight KKT system.
    pub fn project(
        xy: Vec<DVec2>,
        faces: Vec<Face>,
        depths: &[[f64; 3]],
        dag: DepthDag,
    ) -> Result<Self> {
        let mut m = Self::topology(xy, faces)?;
        if depths.len() != m.faces.len() || dag.len() != m.faces.len() {
            return Err(invalid("face count mismatch"));
        }
        m.dag = dag;
        let mut counts = vec![0.; m.edges.len()];
        for (row, z) in m.boundary.iter().zip(depths) {
            for (k, &(e, s)) in row.iter().enumerate() {
                m.zeta[e] += s * (z[(k + 1) % 3] - z[k]);
                counts[e] += 1.;
            }
        }
        for (v, n) in m.zeta.iter_mut().zip(counts) {
            *v /= n
        }
        if m.residual() > 1e-14 {
            dec::project_closed(&mut m)?
        }
        m.validate()?;
        Ok(m)
    }
}
