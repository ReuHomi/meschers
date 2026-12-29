use mescher::{render::*, *};

#[test]
fn cycles_and_crossings_are_distinct_errors() -> Result<()> {
    assert!(matches!(DepthDag::new(3,vec![[0,1],[1,2],[2,0]]),Err(Error::Cycle(f)) if f.len()==3));
    let a = [DVec3::ZERO, DVec3::X, DVec3::Y];
    let b = [DVec3::Z, DVec3::X - DVec3::Z, DVec3::Y];
    assert!(matches!(
        DepthDag::from_triangles(&[a, b]),
        Err(Error::Crossing(..))
    ));
    let far = a.map(|p| p - DVec3::Z);
    let apart = a.map(|p| p + DVec3::X);
    let dag = DepthDag::from_triangles(&[a, far, apart])?;
    assert_eq!(dag.arcs(), &[[1, 0]]);
    assert_eq!(dag.order()?, vec![1, 0, 2]);
    Ok(())
}
#[test]
fn obj_overlap_uses_the_depth_on_the_overlap() -> Result<()> {
    // The large triangle has greater mean depth, but lies behind the
    // smaller triangle throughout the projected intersection.
    let m =
        from_obj("v 0 0 0\nv 4 0 12\nv 0 4 0\nv 0 0 2\nv 0.5 0 2\nv 0 0.5 2\nf 1 2 3\nf -3 -2 -1")?;
    assert_eq!(m.dag().arcs(), &[[0, 1]]);
    assert!(m.hodge()?.possible(1e-9));
    assert!(m.operators().geodesic(0, 0.1).is_err());
    let sub = m.subdivide()?;
    assert!(!sub.dag().arcs().is_empty());
    for &[i, j] in sub.dag().arcs() {
        assert!(i < 4 && j >= 4)
    }
    Ok(())
}
#[test]
fn images_encode_geometry_light_and_scalars() -> Result<()> {
    let m = penrose()?;
    let mut view = View {
        size: 128,
        ..View::default()
    };
    let mut a = vec![];
    view.png(&m, &mut a)?;
    let mut dec = png::Decoder::new(std::io::Cursor::new(&a))
        .read_info()
        .unwrap();
    let mut rgb = vec![0; dec.output_buffer_size().unwrap()];
    let info = dec.next_frame(&mut rgb).unwrap();
    assert_eq!((info.width, info.height), (128, 128));
    let filled = rgb
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|c| *c != &rgb[..3])
        .count();
    assert!((4000..9000).contains(&filled));
    view.light = DVec3::X;
    let mut b = vec![];
    view.png(&m, &mut b)?;
    assert_ne!(a, b);
    let data = normalize(&m.operators().geodesic(0, 1.)?);
    view.field = Some(&data);
    let mut c = vec![];
    view.png(&m, &mut c)?;
    assert_ne!(b, c);
    view.wire = true;
    let svg = view.svg(&m)?;
    assert_eq!(svg.matches("<polygon").count(), m.faces().len());
    assert!(svg.ends_with("</svg>"));
    Ok(())
}
