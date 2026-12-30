//! Compare the two conventional embeddings and the effects of ordering.
use glam::DQuat;
use mescher::{
    Mescher, Result, Smooth, fourbar, hexagon, penrose,
    render::{Shading, View},
    stairs, weave,
};
use std::{
    fs::{self, File},
    path::PathBuf,
};

fn main() -> Result<()> {
    let root = PathBuf::from(std::env::args_os().nth(1).unwrap_or("target/study".into()));
    fs::create_dir_all(&root)?;
    let draw = |name: &str, m: &Mescher, shading| {
        View {
            size: 720,
            ..View::default()
        }
        .png_with_shading(m, shading, File::create(root.join(format!("{name}.png")))?)
    };
    let p = penrose()?;
    let cut = p.cut(&[[8, 9], [9, 10], [10, 11], [11, 8]])?;
    for (name, obj) in [("cut", cut), ("bent", p.bent()?)] {
        fs::write(root.join(format!("{name}.obj")), obj.to_obj())?;
        // Only conventional meshes are rotated. The Mescher camera stays fixed.
        let turn = DQuat::from_rotation_x(0.21) * DQuat::from_rotation_y(-0.19);
        let points: Vec<_> = obj.vertices.iter().map(|&v| turn * v).collect();
        let rotated = Mescher::from_triangles(&points, &obj.faces)?;
        draw(name, &rotated, Shading::Flat)?;
    }
    let woven = weave()?;
    draw("weave", &woven, Shading::Flat)?;
    let edited = woven.layer(&(40..60).collect::<Vec<_>>(), &(0..20).collect::<Vec<_>>())?;
    draw("over", &edited, Shading::Flat)?;
    let round = |m: &Mescher, time| {
        m.subdivide()?
            .subdivide()?
            .subdivide()?
            .smooth(Smooth::Both, time)
    };
    draw("polished", &round(&p, 0.09)?, Shading::Smooth)?;
    draw("fourbar", &fourbar()?, Shading::Flat)?;
    draw("hexagon", &hexagon()?, Shading::Flat)?;
    draw("stairs", &round(&stairs()?, 0.05)?, Shading::Smooth)?;
    Ok(())
}
