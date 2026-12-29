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
