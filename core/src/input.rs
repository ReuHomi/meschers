use crate::{DVec2, DVec3, DepthDag, Error, Face, Mescher, Result, invalid};
use glam::IVec3;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::f64::consts::TAU;

fn assemble(
    xy: Vec<DVec2>,
    faces: Vec<Face>,
    triangles: Vec<[DVec3; 3]>,
    period: Option<f64>,
    refresh: bool,
) -> Result<Mescher> {
    let dag = DepthDag::periodic(&triangles, period)?;
    let depths: Vec<_> = triangles.iter().map(|f| f.map(|v| v.z)).collect();
    let mut m = Mescher::project(xy, faces, &depths, dag)?;
    if refresh {
        m.charts = Some(crate::mesh::Charts {
            offsets: depths.iter().map(|z| z[0]).collect(),
            period,
        })
    }
    Ok(m)
}

/// A tilted torus with a single global depth potential.
pub fn torus() -> Result<Mescher> {
    let (n, m) = (40, 16);
    let id = |i: usize, j: usize| (i % n) * m + j % m;
    let mut vertices = vec![];
    let mut faces = vec![];
    let rotation = glam::DQuat::from_rotation_x(0.72);
    for i in 0..n {
        for j in 0..m {
            let (su, cu) = (TAU * i as f64 / n as f64).sin_cos();
            let (sv, cv) = (TAU * j as f64 / m as f64).sin_cos();
            let r = 2. + 0.66 * cv;
            vertices.push(rotation * DVec3::new(r * cu, r * su, 0.66 * sv));
            let [a, b, c, d] = [id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)];
            faces.extend([[a, b, c], [a, c, d]]);
        }
    }
    let triangles = faces.iter().map(|face| face.map(|v| vertices[v])).collect();
    assemble(
        vertices.into_iter().map(DVec3::truncate).collect(),
        faces,
        triangles,
        None,
        true,
    )
}

/// Boundary of a periodic staircase of unit cubes. One circuit advances
/// (L,L,L), exactly parallel to the orthographic view direction.
pub fn penrose() -> Result<Mescher> {
    const L: i32 = 5;
    let axes = [IVec3::X, IVec3::Y, IVec3::Z];
    let canonical = |p: IVec3| p - IVec3::splat(L * p.z.div_euclid(L));
    let camera = |p: IVec3| {
        let v = p.as_dvec3();
        DVec3::new(
            (2. * v.x - v.y - v.z) / 6f64.sqrt(),
            (v.y - v.z) / 2f64.sqrt(),
            v.element_sum() / 3f64.sqrt(),
        )
    };
    let mut cubes = vec![];
    let mut p = IVec3::ZERO;
    for dir in axes {
        for _ in 0..L {
            cubes.push(p);
            p += dir
        }
    }
    let occupied: HashSet<_> = cubes.iter().copied().collect();
    let mut ids = HashMap::new();
    let mut xy = vec![];
    let mut faces = vec![];
    let mut triangles = vec![];
    for p in cubes {
        for (k, axis) in axes.iter().enumerate() {
            for sign in [-1, 1] {
                if occupied.contains(&canonical(p + *axis * sign)) {
                    continue;
                }
                let a = if sign > 0 { p + *axis } else { p };
                let (u, v) = (axes[(k + 1) % 3], axes[(k + 2) % 3]);
                let mut quad = [a, a + u, a + u + v, a + v];
                if sign < 0 {
                    quad.swap(1, 3)
                }
                let indices = quad.map(|q| {
                    *ids.entry(canonical(q)).or_insert_with(|| {
                        xy.push(camera(q).truncate());
                        xy.len() - 1
                    })
                });
                for corners in [[0, 1, 2], [0, 2, 3]] {
                    faces.push(corners.map(|k| indices[k]));
                    triangles.push(corners.map(|k| camera(quad[k])));
                }
            }
        }
    }
    assemble(xy, faces, triangles, Some(L as f64 * 3f64.sqrt()), true)
}

fn index(s: &str, n: usize) -> Option<usize> {
    let i = s.split('/').next()?.parse::<isize>().ok()?;
    let v = if i < 0 {
        n.checked_add_signed(i)?
    } else {
        usize::try_from(i).ok()?.checked_sub(1)?
    };
    (v < n).then_some(v)
}

fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i]
    }
    i
}

fn key(p: DVec3) -> [u64; 2] {
    p.truncate()
        .to_array()
        .map(|v| if v == 0. { 0 } else { v.to_bits() })
}

// Auto-weld only reversed copies of boundary edges, leaving unrelated
// layers at coincident screen points separate. When several sheets share a
// projected edge, copies with equal depths match first. At most one pair with
// different depths may remain, because any other choice would be arbitrary.
fn seams(vertices: &[DVec3], faces: &[Face]) -> Result<Vec<[usize; 2]>> {
    let directed = || faces.iter().flat_map(|&[a, b, c]| [[a, b], [b, c], [c, a]]);
    let edges: HashSet<_> = directed().collect();
    // Both lists store endpoints in the order of the screen key.
    let mut groups: BTreeMap<_, [Vec<[usize; 2]>; 2]> = BTreeMap::new();
    for [i, j] in directed() {
        if edges.contains(&[j, i]) {
            continue;
        }
        let (a, b) = (key(vertices[i]), key(vertices[j]));
        match a.cmp(&b) {
            Ordering::Less => groups.entry([a, b]).or_default()[0].push([i, j]),
            Ordering::Greater => groups.entry([b, a]).or_default()[1].push([j, i]),
            Ordering::Equal => {}
        }
    }
    let mut pairs = vec![];
    let mut weld = |[i, j]: [usize; 2], [u, v]: [usize; 2]| pairs.extend([[i, u], [j, v]]);
    for [mut left, mut right] in groups.into_values() {
        if left.len() > 1 || right.len() > 1 {
            let same = |p: &[usize; 2], q: &[usize; 2]| {
                (0..2).all(|k| vertices[p[k]].z == vertices[q[k]].z)
            };
            // Only one-to-one matches qualify. Exact duplicates stay ambiguous.
            let (l, r) = (left.clone(), right.clone());
            let unique = |p: &[usize; 2], own: &[[usize; 2]], other: &[[usize; 2]]| {
                let count = |edges: &[[usize; 2]]| edges.iter().filter(|q| same(p, q)).count();
                count(own) == 1 && count(other) == 1
            };
            left.retain(|p| !unique(p, &l, &r));
            right.retain(|q| !unique(q, &r, &l));
            for p in l.iter().filter(|p| unique(p, &l, &r)) {
                for q in r.iter().filter(|q| same(p, q)) {
                    weld(*p, *q)
                }
            }
        }
        match (left.as_slice(), right.as_slice()) {
            ([], _) | (_, []) => {}
            ([p], [q]) => weld(*p, *q),
            ([[i, j], ..], _) => {
                return Err(Error::Invalid(format!(
                    "ambiguous seam at OBJ edge {} {}; several sheets share its projection, so add # weld or # no-weld comments",
                    i + 1,
                    j + 1
                )));
            }
        }
    }
    Ok(pairs)
}

/// Import oriented OBJ triangles. Comments of the form "# weld 1 7"
/// enumerate seam pairs explicitly. "# no-weld" disables automatic matching.
pub fn from_obj(input: &str) -> Result<Mescher> {
    ObjOptions::default().read(input)
}

/// Controls whether to infer seam pairs and test projected overlaps on import.
/// Explicit weld comments are always honored.
#[derive(Default, Clone, Copy)]
pub struct ObjOptions {
    pub no_auto_weld: bool,
    pub geometry_only: bool,
}
impl ObjOptions {
    pub fn read(self, input: &str) -> Result<Mescher> {
        let mut vertices = vec![];
        let mut faces = vec![];
        let mut weld = vec![];
        let mut automatic = !self.no_auto_weld;
        for (line, s) in input.lines().enumerate() {
            let err = || {
                Error::Invalid(format!(
                    "invalid OBJ vertex, weld or triangular face on line {}",
                    line + 1
                ))
            };
            let mut words = s.split_whitespace();
            match words.next() {
                Some("v") => {
                    let mut number = || {
                        words
                            .next()
                            .and_then(|w| w.parse::<f64>().ok())
                            .ok_or_else(err)
                    };
                    let point = DVec3::new(number()?, number()?, number()?);
                    if !point.is_finite() {
                        return Err(err());
                    }
                    vertices.push(point);
                }
                Some("f") => {
                    let mut next = || {
                        words
                            .next()
                            .and_then(|s| index(s, vertices.len()))
                            .ok_or_else(err)
                    };
                    faces.push([next()?, next()?, next()?]);
                    if words.next().is_some_and(|w| !w.starts_with('#')) {
                        return Err(err());
                    }
                }
                Some("#") => match words.next() {
                    Some("weld") => {
                        automatic = false;
                        let mut next = || {
                            words
                                .next()
                                .and_then(|s| index(s, vertices.len()))
                                .ok_or_else(err)
                        };
                        weld.push([next()?, next()?]);
                    }
                    Some("no-weld") => automatic = false,
                    _ => {}
                },
                _ => {}
            }
        }
        if automatic {
            weld = seams(&vertices, &faces)?
        }
        let mut parent: Vec<_> = (0..vertices.len()).collect();
        for [a, b] in weld {
            if key(vertices[a]) != key(vertices[b]) {
                return Err(invalid("seam endpoints must agree in screen space"));
            }
            let (i, j) = (root(&mut parent, a), root(&mut parent, b));
            parent[i.max(j)] = i.min(j);
        }
        let triangles: Vec<_> = faces.iter().map(|f| f.map(|v| vertices[v])).collect();
        let mut ids = HashMap::new();
        let mut xy = vec![];
        for (i, p) in vertices.iter().enumerate() {
            let r = root(&mut parent, i);
            if r == i {
                ids.insert(i, xy.len());
                xy.push(p.truncate())
            }
        }
        for f in &mut faces {
            *f = f.map(|v| ids[&root(&mut parent, v)])
        }
        if self.geometry_only {
            let dag = DepthDag::new(faces.len(), vec![])?;
            let depths: Vec<_> = triangles.iter().map(|t| t.map(|p| p.z)).collect();
            Mescher::project(xy, faces, &depths, dag)
        } else {
            assemble(xy, faces, triangles, None, false)
        }
    }
}

/// Four ridged ribbons with alternating over-under constraints. Each ribbon
/// has a global potential. No consistent ordering of entire ribbons exists.
pub fn weave() -> Result<Mescher> {
    let mut xy = vec![];
    let mut faces = vec![];
    let mut heights = vec![];
    let stops = [-3., -1.8, -0.6, 0.6, 1.8, 3.];
    for strip in 0..4 {
        let vertical = strip >= 2;
        let center = if strip % 2 == 0 { -1.2 } else { 1.2 };
        let first = xy.len();
        for x in stops {
            for u in [-0.6, 0., 0.6] {
                let y = center + u;
                xy.push(if vertical {
                    DVec2::new(y, -x)
                } else {
                    DVec2::new(x, y)
                });
                heights.push(if u == 0. { 0.45 } else { 0. });
            }
        }
        for i in 0..5 {
            for j in 0..2 {
                let a = first + 3 * i + j;
                faces.extend([[a, a + 3, a + 4], [a, a + 4, a + 1]]);
            }
        }
    }
    let depths: Vec<_> = faces.iter().map(|f| f.map(|v| heights[v])).collect();
    let mut m = Mescher::project(xy, faces, &depths, DepthDag::new(80, vec![])?)?;
    let group = |i: usize| (i * 20..(i + 1) * 20).collect::<Vec<usize>>();
    for (back, front) in [(0, 2), (2, 1), (1, 3), (3, 0)] {
        m = m.layer(&group(back), &group(front))?;
    }
    Ok(m)
}

impl Mescher {
    /// Accept an indexed triangle mesh in camera coordinates without
    /// automatically welding any coincident vertices.
    pub fn from_triangles(vertices: &[DVec3], faces: &[Face]) -> Result<Self> {
        if vertices.iter().any(|p| !p.is_finite())
            || faces.iter().flatten().any(|&i| i >= vertices.len())
        {
            return Err(invalid("non-finite point or out-of-range vertex"));
        }
        let triangles = faces.iter().map(|f| f.map(|v| vertices[v])).collect();
        assemble(
            vertices.iter().map(|v| v.truncate()).collect(),
            faces.to_vec(),
            triangles,
            None,
            true,
        )
    }
}
