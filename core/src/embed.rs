//! Recover conventional triangle meshes from a depth one-form (Section 4.6).
use crate::{DVec3, Face, Mescher, Result, invalid};
use std::{
    collections::{HashMap, VecDeque},
    fmt::Write,
};

/// A 3D triangle mesh. Face order and each corner's source vertex are preserved.
#[derive(Debug, Clone)]
pub struct Embedding {
    pub vertices: Vec<DVec3>,
    pub faces: Vec<Face>,
    pub source_vertices: Vec<usize>,
    /// Undirected pairs of original vertex IDs separated by the cut.
    pub seams: Vec<[usize; 2]>,
}

impl Embedding {
    /// Plain Wavefront OBJ. Keep coincident seam endpoints separate on reimport.
    pub fn to_obj(&self) -> String {
        let mut s = String::from("# no-weld\n");
        for [a, b] in &self.seams {
            writeln!(s, "# seam {a} {b}").unwrap()
        }
        for p in &self.vertices {
            writeln!(s, "v {} {} {}", p.x, p.y, p.z).unwrap()
        }
        for [a, b, c] in &self.faces {
            writeln!(s, "f {} {} {}", a + 1, b + 1, c + 1).unwrap()
        }
        s
    }
}

/// One directed loop, including its repeated starting vertex.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DepthLoop {
    pub vertices: Vec<usize>,
    pub period: f64,
}

impl Mescher {
    /// Return a fundamental cycle with nonzero signed depth, if one exceeds
    /// the absolute tolerance. This is a witness, not a shortest-loop search.
    pub fn depth_loop(&self, tolerance: f64) -> Result<Option<DepthLoop>> {
        if !tolerance.is_finite() || tolerance <= 0. {
            return Err(invalid("loop tolerance must be finite and positive"));
        }
        let n = self.xy.len();
        let mut neighbors = vec![vec![]; n];
        for (&[a, b], &dz) in self.edges.iter().zip(&self.zeta) {
            neighbors[a].push((b, dz));
            neighbors[b].push((a, -dz));
        }
        let mut parent = vec![usize::MAX; n];
        let mut depth = vec![0.; n];
        for root in 0..n {
            if parent[root] != usize::MAX {
                continue;
            }
            parent[root] = root;
            let mut queue = VecDeque::from([root]);
            while let Some(i) = queue.pop_front() {
                for &(j, dz) in &neighbors[i] {
                    if parent[j] == usize::MAX {
                        parent[j] = i;
                        depth[j] = depth[i] + dz;
                        queue.push_back(j);
                    }
                }
            }
        }
        let path = |mut v: usize| {
            let mut p = vec![v];
            while parent[v] != v {
                v = parent[v];
                p.push(v)
            }
            p
        };
        for (&[a, b], &dz) in self.edges.iter().zip(&self.zeta) {
            let period = depth[a] + dz - depth[b];
            if period.abs() > tolerance {
                let (mut left, mut right) = (path(a), path(b));
                while left.len() > 1
                    && right.len() > 1
                    && left[left.len() - 2] == right[right.len() - 2]
                {
                    left.pop();
                    right.pop();
                }
                left.reverse();
                left.extend(right);
                return Ok(Some(DepthLoop {
                    vertices: left,
                    period,
                }));
            }
        }
        Ok(None)
    }

    /// Keep connectivity and screen coordinates. Remove the harmonic component.
    pub fn bent(&self) -> Result<Embedding> {
        let z = self.hodge()?.potential;
        let vertices: Vec<_> = self.xy.iter().zip(z).map(|(p, z)| p.extend(z)).collect();
        for face in &self.faces {
            let [a, b, c] = face.map(|v| vertices[v]);
            if (b - a).cross(c - a).try_normalize().is_none() {
                return Err(invalid("bending collapses a triangle; use a cut instead"));
            }
        }
        Ok(Embedding {
            vertices,
            faces: self.faces.clone(),
            source_vertices: (0..self.xy.len()).collect(),
            seams: vec![],
        })
    }

    /// Integrate in face charts. With no explicit seam, cut inconsistent
    /// non-tree adjacencies. A supplied seam must resolve all periods.
    pub fn cut(&self, seam: &[[usize; 2]]) -> Result<Embedding> {
        let mut incident = vec![Vec::new(); self.edges.len()];
        for (i, row) in self.boundary.iter().enumerate() {
            for (k, &(e, _)) in row.iter().enumerate() {
                incident[e].push((i, k))
            }
        }
        let ids: HashMap<_, _> = self
            .edges
            .iter()
            .enumerate()
            .map(|(i, &p)| (p, i))
            .collect();
        let mut split = vec![false; self.edges.len()];
        for &[a, b] in seam {
            let key = [a.min(b), a.max(b)];
            let &e = ids
                .get(&key)
                .ok_or_else(|| invalid("seam contains a missing edge"))?;
            if incident[e].len() != 2 {
                return Err(invalid("seam must use interior edges"));
            }
            split[e] = true;
        }
        let local: Vec<_> = (0..self.faces.len())
            .map(|i| self.local(i).map(|p| p.z))
            .collect();
        let mut offsets = vec![None; self.faces.len()];
        for start in 0..self.faces.len() {
            if offsets[start].is_some() {
                continue;
            }
            offsets[start] = Some(0.);
            let mut queue = VecDeque::from([start]);
            while let Some(i) = queue.pop_front() {
                for (k, &(e, _)) in self.boundary[i].iter().enumerate() {
                    if split[e] {
                        continue;
                    }
                    for &(j, l) in &incident[e] {
                        if i == j {
                            continue;
                        }
                        // Edge winding is reversed in the adjacent face.
                        let z = offsets[i].unwrap() + local[i][k] - local[j][(l + 1) % 3];
                        match offsets[j] {
                            None => {
                                offsets[j] = Some(z);
                                queue.push_back(j)
                            }
                            Some(old) if (old - z).abs() > 1e-9 => {
                                if !seam.is_empty() {
                                    return Err(invalid(
                                        "insufficient seam; a nonzero depth period remains",
                                    ));
                                }
                                split[e] = true;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        // A vertex splits once per connected fan of face corners. Merging
        // solely by depth would rejoin intentional cuts through flat regions.
        let mut links = vec![vec![]; self.faces.len() * 3];
        let mut seams = vec![];
        for (e, pair) in incident.iter().enumerate() {
            let &[(i, k), (j, l)] = pair.as_slice() else {
                continue;
            };
            if split[e] {
                seams.push(self.edges[e]);
                continue;
            }
            for d in 0..2 {
                let a = i * 3 + (k + d) % 3;
                let b = j * 3 + (l + 1 - d) % 3;
                links[a].push(b);
                links[b].push(a);
            }
        }
        let mut vertices = vec![];
        let mut source_vertices = vec![];
        let mut corners = vec![usize::MAX; links.len()];
        for start in 0..links.len() {
            if corners[start] != usize::MAX {
                continue;
            }
            let v = self.faces[start / 3][start % 3];
            let z = offsets[start / 3].unwrap() + local[start / 3][start % 3];
            let mut stack = vec![start];
            while let Some(c) = stack.pop() {
                if corners[c] != usize::MAX {
                    continue;
                }
                if (offsets[c / 3].unwrap() + local[c / 3][c % 3] - z).abs() > 1e-9 {
                    return Err(invalid("inconsistent depth across a cut vertex"));
                }
                corners[c] = vertices.len();
                stack.extend(&links[c]);
            }
            vertices.push(self.xy[v].extend(z));
            source_vertices.push(v);
        }
        let faces = corners.as_chunks::<3>().0.to_vec();
        for (e, pair) in incident.iter().enumerate() {
            if !split[e] {
                continue;
            }
            let (i, k) = pair[0];
            let (j, l) = pair[1];
            if faces[i][k] == faces[j][(l + 1) % 3] && faces[i][(k + 1) % 3] == faces[j][l] {
                return Err(invalid(
                    "isolated seam edge; extend the path or close the loop",
                ));
            }
        }
        Ok(Embedding {
            vertices,
            faces,
            source_vertices,
            seams,
        })
    }
}
