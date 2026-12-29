use mescher::{
    render::{Shading, View},
    *,
};

#[test]
fn witness_is_a_closed_walk_with_the_reported_period() -> Result<()> {
    for mesh in [
        penrose()?,
        penrose()?.smooth(Smooth::Both, 0.05)?,
        penrose()?.subdivide()?,
    ] {
        let cycle = mesh.depth_loop(1e-9)?.unwrap();
        assert_eq!(cycle.vertices.first(), cycle.vertices.last());
        let mut measured = 0.;
        for pair in cycle.vertices.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let i = mesh
                .edges()
                .iter()
                .position(|e| *e == [a.min(b), a.max(b)])
                .unwrap();
            measured += if a < b {
                mesh.zeta()[i]
            } else {
                -mesh.zeta()[i]
            };
        }
        assert!((cycle.period - measured).abs() < 1e-10);
        assert!((measured.abs() - 5. * 3f64.sqrt()).abs() < 1e-9);
    }
    assert!(torus()?.depth_loop(1e-9)?.is_none());
    assert!(weave()?.depth_loop(0.).is_err());
    Ok(())
}

fn verify_cut(m: &Mescher, cut: &Embedding) {
    assert_eq!(cut.faces.len(), m.faces().len());
    for (i, f) in cut.faces.iter().enumerate() {
        assert_eq!(f.map(|id| cut.source_vertices[id]), m.faces()[i]);
        let xyz = f.map(|id| cut.vertices[id]);
        let local = m.local(i);
        for j in 0..3 {
            assert_eq!(xyz[j].truncate(), local[j].truncate());
            assert!(((xyz[j] - xyz[0]) - (local[j] - local[0])).length() < 1e-10);
        }
    }
}

#[test]
fn automatic_cut_preserves_every_local_triangle() -> Result<()> {
    for m in [
        penrose()?,
        penrose()?.subdivide()?,
        from_obj(include_str!("../../examples/cut.obj"))?,
    ] {
        let cut = m.cut(&[])?;
        assert!(!cut.seams.is_empty());
        verify_cut(&m, &cut);
        let read = from_obj(&cut.to_obj())?;
        assert_eq!(read.xy().len(), cut.vertices.len());
        assert!(read.hodge()?.possible(1e-9));
        verify_cut(&m, &m.cut(&cut.seams)?);
    }
    let t = torus()?;
    let exact = t.cut(&[])?;
    assert!(exact.seams.is_empty());
    assert_eq!(exact.vertices.len(), t.xy().len());
    verify_cut(&t, &exact);
    Ok(())
}

#[test]
fn explicit_seam_opens_the_requested_section() -> Result<()> {
    let m = penrose()?;
    let cut = m.cut(&[[8, 9], [9, 10], [10, 11], [11, 8]])?;
    assert_eq!(cut.vertices.len(), 64);
    assert_eq!(cut.seams.len(), 4);
    verify_cut(&m, &cut);
    assert!(m.cut(&[[8, 9]]).is_err());
    assert!(m.cut(&[[800, 900]]).is_err());
    let ramp = from_obj(include_str!("../../examples/cut.obj"))?;
    assert!(ramp.cut(&[[0, 2]]).is_err());
    Ok(())
}

#[test]
fn bent_keeps_topology_and_removes_only_omega() -> Result<()> {
    let m = penrose()?;
    let obj = m.bent()?;
    let read = from_obj(&obj.to_obj())?;
    assert_eq!(m.faces(), read.faces());
    assert_eq!(m.xy(), read.xy());
    assert!(read.hodge()?.possible(1e-9));
    let h = m.hodge()?;
    for (i, &z) in read.zeta().iter().enumerate() {
        assert!((m.zeta()[i] - h.omega[i] - z).abs() < 1e-10)
    }
    Ok(())
}

#[test]
fn changing_visibility_leaves_intrinsic_data_intact() -> Result<()> {
    let m = weave()?;
    let edited = m.layer(&(40..60).collect::<Vec<_>>(), &(0..20).collect::<Vec<_>>())?;
    assert_ne!(edited.dag().arcs(), m.dag().arcs());
    assert_eq!(edited.zeta(), m.zeta());
    assert_eq!(edited.xy(), m.xy());
    assert_eq!(edited.operators().areas, m.operators().areas);
    assert!(edited.hodge()?.possible(1e-9));
    assert!(edited.layer(&[0], &[0]).is_err());
    assert!(edited.layer(&[0], &[20]).is_err());
    assert_ne!(View::default().svg(&edited)?, View::default().svg(&m)?);
    Ok(())
}

#[test]
fn order_edit_detects_indirect_cycles() -> Result<()> {
    let m = from_obj(
        "# no-weld\nv 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 0 1\nv 1 0 1\nv 0 1 1\nv 0 0 2\nv 1 0 2\nv 0 1 2\nf 1 2 3\nf 4 5 6\nf 7 8 9",
    )?;
    assert!(matches!(m.layer(&[2], &[0]), Err(Error::Cycle(_))));
    assert_eq!(m.dag().order()?, vec![0, 1, 2]);
    Ok(())
}

#[test]
fn geometry_import_can_ignore_crossing_projections() -> Result<()> {
    let obj = "v 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 0 -1\nv 1 0 1\nv 0 1 1\nf 1 2 3\nf 4 5 6";
    assert!(matches!(from_obj(obj), Err(Error::Crossing(..))));
    let m = ObjOptions {
        geometry_only: true,
        no_auto_weld: true,
    }
    .read(obj)?;
    assert!(m.dag().arcs().is_empty());
    assert!(m.hodge()?.possible(1e-9));
    assert!(Mescher::from_triangles(&[], &[[0, 1, 2]]).is_err());
    Ok(())
}

#[test]
fn smooth_shading_preserves_flat_patches_and_changes_curved_surfaces() -> Result<()> {
    let flat = Mescher::from_triangles(&[DVec3::ZERO, DVec3::X, DVec3::Y], &[[0, 1, 2]])?;
    let view = View {
        size: 96,
        ..View::default()
    };
    for (m, constant) in [(flat, true), (torus()?, false)] {
        let mut a = vec![];
        let mut b = vec![];
        view.png(&m, &mut a)?;
        view.png_with_shading(&m, Shading::Smooth, &mut b)?;
        assert_eq!(a == b, constant);
        assert_eq!(
            view.svg(&m)? == view.svg_with_shading(&m, Shading::Smooth)?,
            constant
        );
    }
    Ok(())
}

#[test]
fn unordered_depth_input_recovers_the_original_mesh() -> Result<()> {
    let p = penrose()?;
    let mut input: Vec<_> = p
        .edges()
        .iter()
        .zip(p.zeta())
        .rev()
        .map(|(&[a, b], &z)| (b, a, -z))
        .collect();
    let build = |values: &[(usize, usize, f64)]| {
        Mescher::from_depth_edges(
            p.xy().to_vec(),
            p.faces().to_vec(),
            values,
            p.dag().arcs().to_vec(),
        )
    };
    let m = build(&input)?;
    assert_eq!(m.zeta(), p.zeta());
    assert_eq!(m.dag().arcs(), p.dag().arcs());
    assert!(build(&input[1..]).is_err());
    input[0].2 += 1.;
    assert!(build(&input).is_err());
    input[0] = input[1];
    assert!(build(&input).is_err());
    Ok(())
}
