use mescher::{render::*, *};
use std::{
    fs::{File, create_dir_all},
    path::PathBuf,
};

fn main() -> Result<()> {
    let root = PathBuf::from(std::env::args_os().nth(1).unwrap_or("assets".into()));
    create_dir_all(&root)?;
    let draw = |name: &str, m: &Mescher, light: DVec3, field: Option<&[f64]>| {
        View {
            light,
            field,
            ..View::default()
        }
        .png(m, File::create(root.join(format!("{name}.png")))?)
    };
    let p = penrose()?;
    draw("penrose", &p, KEY, None)?;
    draw("torus", &torus()?, KEY, None)?;
    draw("east", &p, DVec3::new(1., 0.1, 0.4), None)?;
    draw("below", &p, DVec3::new(-0.2, -1., 0.65), None)?;
    let mut m = p;
    for _ in 0..3 {
        m = m.subdivide()?
    }
    for (name, mode) in [
        ("depth", Smooth::Depth),
        ("screen", Smooth::Screen),
        ("both", Smooth::Both),
    ] {
        draw(name, &m.smooth(mode, 0.09)?, KEY, None)?;
    }
    let op = m.operators();
    let d = op.geodesic(0, op.mean_edge.powi(2))?;
    let heat = op.heat(0, 1.8)?;
    draw("distance", &m, KEY, Some(&normalize(&d)))?;
    draw("heat", &m, KEY, Some(&normalize(&heat)))?;
    Ok(())
}
