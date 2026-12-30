use mescher::*;
const CUT: &str = include_str!("../../examples/cut.obj");
fn max_abs(v: &[f64]) -> f64 {
    v.iter().copied().map(f64::abs).fold(0., f64::max)
}
fn difference(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0., f64::max)
}

#[test]
fn presets_and_hodge_conditions() -> Result<()> {
    let t = torus()?;
    assert!(t.hodge()?.norm() < 1e-9);
    let p = penrose()?;
    let h = p.hodge()?;
    assert!(h.norm() > 1.);
    assert!(!h.possible(h.norm()));
    assert!(p.residual() < 1e-10);
    let op = p.operators();
    assert!(max_abs(&apply(&op.d12, &h.omega)) < 1e-10);
    let weighted: Vec<_> = op.star1.iter().zip(&h.omega).map(|(w, x)| w * x).collect();
    let div = apply(&op.d01.transpose_view().to_csr(), &weighted);
    assert!(max_abs(&div) < 1e-10);
    assert!(max_abs(&op.delta1(&h.omega)?) < 1e-9);
    Ok(())
}

#[test]
fn fem_equals_dec_entry_by_entry() -> Result<()> {
    for m in [penrose()?, torus()?, from_obj(CUT)?] {
        let op = m.operators();
        let n = m.xy().len();
        let mut fem = vec![vec![0.; n]; n];
        for g in &op.gradients {
            for (row, a) in g.outer_iterator().zip(&op.areas) {
                for (i, gi) in row.iter() {
                    for (j, gj) in row.iter() {
                        fem[i][j] += gi * a * gj
                    }
                }
            }
        }
        let mut max_error: f64 = 0.;
        for (i, row) in fem.iter().enumerate() {
            for (j, &v) in row.iter().enumerate() {
                max_error = max_error.max((v - op.stiffness.get(i, j).copied().unwrap_or(0.)).abs())
            }
        }
        println!("{} vertices, FEM vs DEC max error {max_error:e}", n);
        assert!(max_error < 1e-9);
        assert!((&op.d12 * &op.d01).data().iter().all(|&v| v == 0.));
        for a in &op.angles {
            assert!((a.iter().sum::<f64>() - std::f64::consts::PI).abs() < 1e-12)
        }
        assert!((op.star0.iter().sum::<f64>() - op.areas.iter().sum::<f64>()).abs() < 1e-10);
    }
    Ok(())
}

#[test]
fn cut_projection_repairs_conflict_without_removing_period() -> Result<()> {
    let cut = from_obj(CUT)?;
    assert_eq!(cut.xy().len(), 8);
    assert!(cut.residual() < 1e-10);
    assert!(cut.hodge()?.norm() > 0.5);
    let open = from_obj(&format!("# no-weld\n{CUT}"))?;
    assert_eq!(open.xy().len(), 10);
    assert!(open.hodge()?.possible(1e-9));
    let explicit = CUT.replace("f 1 3 4", "# weld 1 9\n# weld 2 10\nf 1 3 4");
    assert_eq!(cut.to_json()?, from_obj(&explicit)?.to_json()?);
    Ok(())
}

#[test]
fn kkt_projection_on_closed_surface() -> Result<()> {
    let m = penrose()?;
    let mut z: Vec<_> = (0..m.faces().len())
        .map(|i| m.local(i).map(|p| p.z))
        .collect();
    z[2][0] += 0.4;
    let repaired = Mescher::project(m.xy().to_vec(), m.faces().to_vec(), &z, m.dag().clone())?;
    assert!(repaired.residual() < 1e-10);
    assert!(difference(m.zeta(), repaired.zeta()) > 0.01);
    // The correction is orthogonal to every closed cochain, including m.zeta.
    let mut raw = vec![0.; m.edges().len()];
    for (i, row) in m.operators().d12.outer_iterator().enumerate() {
        for (e, s) in row.iter() {
            let k = m.faces()[i]
                .iter()
                .position(|&v| v == m.edges()[e][usize::from(*s < 0.)])
                .unwrap();
            raw[e] += 0.5 * s * (z[i][(k + 1) % 3] - z[i][k]);
        }
    }
    let dot: f64 = raw
        .iter()
        .zip(repaired.zeta())
        .zip(m.zeta())
        .map(|((a, b), z)| (a - b) * z)
        .sum();
    assert!(dot.abs() < 1e-10);
    Ok(())
}

#[test]
fn smoothing_preserves_the_input_harmonic_representative() -> Result<()> {
    let m = penrose()?;
    let op = m.operators();
    let h = m.hodge()?;
    assert_eq!(m.smooth(Smooth::Both, 0.)?.to_json()?, m.to_json()?);
    for mode in [Smooth::Depth, Smooth::Screen, Smooth::Both] {
        let sm = m.smooth(mode, 0.05)?;
        assert!(sm.residual() < 1e-10);
        let after = op.decompose(sm.zeta())?;
        assert!((h.norm() - after.norm()).abs() < 1e-10);
        assert!(difference(&h.omega, &after.omega) < 1e-10);
        assert_eq!(sm.xy() == m.xy(), matches!(mode, Smooth::Depth));
        assert_eq!(sm.zeta() == m.zeta(), matches!(mode, Smooth::Screen));
        assert!(!sm.hodge()?.possible(1e-9));
    }
    Ok(())
}

#[test]
fn subdivision_halves_each_oriented_edge() -> Result<()> {
    let m = penrose()?;
    let sub = m.subdivide()?;
    assert_eq!(sub.faces().len(), 4 * m.faces().len());
    assert_eq!(sub.xy().len(), m.xy().len() + m.edges().len());
    for (i, &[a, b]) in m.edges().iter().enumerate() {
        let v = m.xy().len() + i;
        for (e, s) in [([a, v], 1.), ([b, v], -1.)] {
            let j = sub.edges().iter().position(|&x| x == e).unwrap();
            assert!((s * sub.zeta()[j] - 0.5 * m.zeta()[i]).abs() < 1e-12)
        }
    }
    assert!(sub.residual() < 1e-10);
    assert!(
        (sub.operators().areas.iter().sum::<f64>() - m.operators().areas.iter().sum::<f64>()).abs()
            < 1e-9
    );
    assert_eq!(
        Mescher::from_json(&sub.to_json()?)?.to_json()?,
        sub.to_json()?
    );
    Ok(())
}

#[test]
fn heat_conserves_mass_and_distance_has_one_source() -> Result<()> {
    for m in [penrose()?.subdivide()?, torus()?] {
        let op = m.operators();
        let t = op.mean_edge.powi(2);
        let u = op.heat(7, t)?;
        let mass: f64 = u.iter().zip(&op.star0).map(|(a, b)| a * b).sum();
        assert!((mass - op.star0[7]).abs() < 1e-10);
        let d = op.geodesic(7, t)?;
        assert_eq!(d[7], 0.);
        assert!(
            d.iter()
                .enumerate()
                .all(|(i, x)| x.is_finite() && (i == 7 || *x > 0.))
        );
        assert!(op.geodesic(d.len(), t).is_err());
    }
    Ok(())
}
#[test]
fn invalid_topology_and_nonfinite_input_are_rejected() {
    let vertices = "v 0 0 0\nv 1 0 0\nv 0 1 0\nv -1 0 0\nv 0 -1 0\n";
    for faces in [
        "f 1 1 1",
        "f 1 2 6",
        "f 1 2 3\nf 1 4 5",
        "f 1 2 3\nf 1 2 5",
        "f 1 2 3 4",
    ] {
        assert!(from_obj(&format!("{vertices}{faces}")).is_err());
    }
    assert!(from_obj("v NaN 0 0").is_err());
}

// Unit quads from x0 to x0 + 1 at constant depth, with no shared vertices.
fn quads(sheets: &[(f64, f64)]) -> String {
    let mut s = String::new();
    for (n, (x, z)) in sheets.iter().enumerate() {
        for (u, v) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
            s += &format!("v {} {v} {z}\n", x + u);
        }
        let i = 4 * n + 1;
        s += &format!("f {i} {} {}\nf {i} {} {}\n", i + 1, i + 2, i + 2, i + 3);
    }
    s
}

#[test]
fn stacked_sheets_weld_by_depth_in_every_run() -> Result<()> {
    // Hash iteration order once selected the sheet that received the seam.
    for _ in 0..50 {
        let m = from_obj(&quads(&[(-1., 0.), (-1., 5.), (0., 0.)]))?;
        assert_eq!(m.xy().len(), 10);
        assert_eq!(max_abs(m.zeta()), 0.);
    }
    let two = from_obj(&quads(&[(-1., 0.), (0., 0.), (-1., 5.), (0., 5.)]))?;
    assert_eq!(two.xy().len(), 12);
    assert_eq!(max_abs(two.zeta()), 0.);
    // One inexact pair can remain after the exact match.
    let rest = from_obj(&quads(&[(-1., 0.), (0., 0.), (-1., 5.), (0., 6.)]))?;
    assert_eq!(rest.xy().len(), 12);
    Ok(())
}

#[test]
fn ambiguous_seams_ask_for_explicit_pairs() -> Result<()> {
    let obj = quads(&[(-1., 0.), (-1., 5.), (0., 2.)]);
    let error = from_obj(&obj).unwrap_err().to_string();
    assert!(error.contains("ambiguous seam"), "{error}");
    assert_eq!(from_obj(&format!("# no-weld\n{obj}"))?.xy().len(), 12);
    let explicit = from_obj(&format!("{obj}# weld 2 9\n# weld 3 12\n"))?;
    assert_eq!(explicit.xy().len(), 10);
    Ok(())
}

#[test]
fn large_coordinates_keep_the_classification() -> Result<()> {
    for scale in [1e-6, 1e3, 1e6, 1e8] {
        for (m, seams) in [(penrose()?, true), (torus()?, false)] {
            let depths: Vec<_> = (0..m.faces().len())
                .map(|i| m.local(i).map(|p| p.z * scale))
                .collect();
            let big = Mescher::project(
                m.xy().iter().map(|p| *p * scale).collect(),
                m.faces().to_vec(),
                &depths,
                m.dag().clone(),
            )?;
            assert_eq!(!big.cut(&[])?.seams.is_empty(), seams, "{scale}");
            assert_eq!(big.hodge()?.possible(1e-9 * scale.max(1.)), !seams);
            assert_eq!(Mescher::from_json(&big.to_json()?)?.zeta(), big.zeta());
        }
        let m = torus()?.bent()?;
        let points: Vec<_> = m.vertices.iter().map(|p| *p * scale).collect();
        let big = Mescher::from_triangles(&points, &m.faces)?;
        assert_eq!(big.dag().arcs().len(), torus()?.dag().arcs().len());
    }
    Ok(())
}

#[test]
fn tolerance_still_rejects_an_open_face() -> Result<()> {
    let build = |scale: f64, gap: f64| {
        Mescher::from_depth_edges(
            vec![DVec2::ZERO, DVec2::X, DVec2::Y],
            vec![[0, 1, 2]],
            &[(0, 1, scale), (1, 2, scale), (2, 0, gap - 2. * scale)],
            vec![],
        )
    };
    assert!(build(1., 1e-9).is_err());
    assert!(build(1e6, 1e-5).is_err());
    assert!(build(1e6, 0.).is_ok());
    assert!(DepthDag::from_triangles(&[[DVec3::NAN; 3]]).is_err());
    Ok(())
}

#[test]
fn impossible_presets_survive_every_operation() -> Result<()> {
    let period = |m: &Mescher| Ok::<_, Error>(m.depth_loop(1e-9)?.unwrap().period.abs());
    for (m, expected) in [
        (penrose()?, 75f64.sqrt()),
        (fourbar()?, 75f64.sqrt()),
        (hexagon()?, 48f64.sqrt()),
        (stairs()?, 24f64.sqrt()),
    ] {
        // A closed surface with one hole, like the torus.
        assert_eq!(m.xy().len() + m.faces().len(), m.edges().len());
        assert!(m.operators().geodesic(0, 1.).is_ok());
        assert!(m.residual() < 1e-12);
        assert!(!m.dag().arcs().is_empty());
        let fine = m.subdivide()?;
        for edited in [
            fine.smooth(Smooth::Screen, 0.05)?,
            fine.smooth(Smooth::Depth, 0.05)?,
            fine.smooth(Smooth::Both, 0.05)?,
            fine,
            m.clone(),
        ] {
            assert!((period(&edited)? - expected).abs() < 1e-9);
        }
        for conventional in [m.cut(&[])?, m.bent()?] {
            let read = from_obj(&conventional.to_obj())?;
            assert!(read.hodge()?.possible(1e-9));
        }
    }
    Ok(())
}

#[test]
fn every_flight_of_the_stairs_climbs() -> Result<()> {
    // The view is (1,1,2) in block coordinates. This is the vertical block
    // axis in camera coordinates.
    let m = stairs()?;
    let up = DVec3::new(0., (1f64 / 3.).sqrt(), (2f64 / 3.).sqrt());
    let normals = m.operators().normals;
    let count = |d: DVec3| normals.iter().filter(|n| n.dot(d) > 1. - 1e-9).count();
    // Two triangles for each tread and each underside.
    assert_eq!((count(up), count(-up)), (32, 32));
    Ok(())
}
