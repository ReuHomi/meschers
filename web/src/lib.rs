//! Numeric WebAssembly interface for `index.html`. It has no bindings generator:
//! arguments are numbers, and results are arrays in the module memory.
//! A returned pointer is valid until the next call.
use mescher::{
    DVec3, Mescher, Result, Smooth, fourbar, hexagon, penrose,
    render::{Shading, View},
    stairs, torus, weave,
};
use std::cell::RefCell;

/// Back and front ribbons of the crossings, in the order that `weave` sets them.
const CROSSINGS: [(usize, usize); 4] = [(0, 2), (2, 1), (1, 3), (3, 0)];

struct Scene {
    mesh: Mescher,
    shading: Shading,
    /// Harmonic norm, period, vertices, edges, faces.
    stats: [f64; 5],
    /// Vertices of the witness loop. The walk goes toward the viewer.
    walk: Vec<(usize, f64)>,
}

impl Scene {
    fn new(preset: u32, rounded: bool, flips: u32) -> Result<Self> {
        let mut mesh = match preset {
            0 => penrose()?,
            1 => fourbar()?,
            2 => hexagon()?,
            3 => stairs()?,
            4 => torus()?,
            _ => weave()?,
        };
        if preset == 5 {
            let ribbon = |i: usize| (i * 20..(i + 1) * 20).collect::<Vec<_>>();
            for (bit, (back, front)) in CROSSINGS.into_iter().enumerate() {
                if flips >> bit & 1 == 1 {
                    mesh = mesh.layer(&ribbon(front), &ribbon(back))?
                }
            }
        }
        // The torus is already fine, and the weave has open borders that shrink.
        let rounded = rounded && preset < 4;
        if rounded {
            for _ in 0..2 {
                mesh = mesh.subdivide()?
            }
            mesh = mesh.smooth(Smooth::Both, 0.05)?
        }
        let witness = mesh.depth_loop(1e-9)?;
        let period = witness.as_ref().map_or(0., |w| w.period);
        let mut vertices = witness.map_or(vec![], |w| w.vertices);
        if period < 0. {
            vertices.reverse()
        }
        let mut depth = 0.;
        let mut walk = vec![];
        for (i, &v) in vertices.iter().enumerate() {
            if i > 0 {
                depth += step(&mesh, vertices[i - 1], v)
            }
            walk.push((v, depth))
        }
        Ok(Self {
            stats: [
                mesh.hodge()?.norm(),
                period.abs(),
                mesh.xy().len() as f64,
                mesh.edges().len() as f64,
                mesh.faces().len() as f64,
            ],
            walk,
            shading: if rounded {
                Shading::Smooth
            } else {
                Shading::Flat
            },
            mesh,
        })
    }
}

fn step(mesh: &Mescher, a: usize, b: usize) -> f64 {
    let key = [a.min(b), a.max(b)];
    let found = mesh
        .edges()
        .iter()
        .zip(mesh.zeta())
        .find(|(e, _)| **e == key);
    found.map_or(f64::NAN, |(_, z)| if a < b { *z } else { -z })
}

#[derive(Default)]
struct State {
    scene: Option<Scene>,
    pixels: Vec<u8>,
    walk: Vec<f64>,
}
thread_local!(static STATE: RefCell<State> = RefCell::default());

/// Build a preset. Bits of `flips` reverse the crossings of the weave.
/// Return 1 on success and 0 on failure.
#[unsafe(no_mangle)]
pub extern "C" fn build(preset: u32, rounded: u32, flips: u32) -> u32 {
    let scene = Scene::new(preset, rounded != 0, flips).ok();
    let done = scene.is_some();
    STATE.with_borrow_mut(|s| s.scene = scene);
    done as u32
}

/// Render `size` by `size` RGBA pixels. Return null on failure.
#[unsafe(no_mangle)]
pub extern "C" fn render(size: u32, x: f64, y: f64, z: f64) -> *const u8 {
    STATE.with_borrow_mut(|s| {
        let Some(scene) = &s.scene else {
            return std::ptr::null();
        };
        let view = View {
            size,
            light: DVec3::new(x, y, z),
            ..View::default()
        };
        let Ok(rgb) = view.rgb(&scene.mesh, scene.shading) else {
            return std::ptr::null();
        };
        s.pixels.clear();
        for [r, g, b] in rgb.as_chunks::<3>().0 {
            s.pixels.extend([*r, *g, *b, 255])
        }
        s.pixels.as_ptr()
    })
}

/// Five values: harmonic norm, size of the period, vertices, edges and faces.
#[unsafe(no_mangle)]
pub extern "C" fn stats() -> *const f64 {
    STATE.with_borrow(|s| {
        s.scene
            .as_ref()
            .map_or(std::ptr::null(), |scene| scene.stats.as_ptr())
    })
}

/// Number of points in the witness loop. It is 0 when every loop closes.
#[unsafe(no_mangle)]
pub extern "C" fn walk_len() -> usize {
    STATE.with_borrow(|s| s.scene.as_ref().map_or(0, |scene| scene.walk.len()))
}

/// Three values for each point: x and y in pixels, and the depth so far.
#[unsafe(no_mangle)]
pub extern "C" fn walk(size: u32) -> *const f64 {
    STATE.with_borrow_mut(|s| {
        s.walk.clear();
        if let Some(scene) = &s.scene {
            let view = View {
                size,
                ..View::default()
            };
            let at = view.positions(&scene.mesh);
            for &(v, depth) in &scene.walk {
                s.walk.extend([at[v].x, at[v].y, depth])
            }
        }
        s.walk.as_ptr()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_climb_by_the_period() -> Result<()> {
        for preset in 0..4 {
            for rounded in [false, true] {
                let s = Scene::new(preset, rounded, 0)?;
                let (first, last) = (s.walk[0], s.walk[s.walk.len() - 1]);
                assert_eq!(first.0, last.0);
                assert!((last.1 - s.stats[1]).abs() < 1e-9 && last.1 > 1.);
            }
        }
        assert!(Scene::new(4, true, 0)?.walk.is_empty());
        Ok(())
    }

    #[test]
    fn each_crossing_changes_the_drawing_and_no_depth() -> Result<()> {
        let plain = Scene::new(5, false, 0)?;
        let mut images = std::collections::HashSet::new();
        for flips in 0..16 {
            let s = Scene::new(5, false, flips)?;
            assert_eq!(s.mesh.zeta(), plain.mesh.zeta());
            assert!(s.walk.is_empty() && s.stats[0] < 1e-9);
            let view = View {
                size: 64,
                ..View::default()
            };
            assert!(images.insert(view.rgb(&s.mesh, s.shading)?));
        }
        Ok(())
    }
}
