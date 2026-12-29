# Meschers

**How far can you walk uphill before you arrive back at the same point?** Follow the three beams of the Penrose triangle. One circuit takes you back to the same vertex, yet the signed depth changes add up to $5\sqrt{3}$.

[Quick start](#quick-start) · [User guide](GUIDE.md) · [How it works](#how-it-works) · [Research notes](RESEARCH.md) · [Original paper](https://doi.org/10.1145/3731422)

| Local lighting | Heat from one vertex | Distance along the surface |
|:---:|:---:|:---:|
| [![A Penrose triangle with three interlocking beams](assets/penrose.png)](assets/penrose.png) | [![Heat spreads in both directions from the lower left](assets/heat.png)](assets/heat.png) | [![Distance increases from indigo to red along the beams](assets/distance.png)](assets/distance.png) |

All three views come from [one mesh](penrose.json). The first uses 120 triangles. Two additional views use 7,680 triangles after three rounds of midpoint subdivision. In the middle, warm colors mark higher temperatures. On the right, they mark points farther from the same source.

This is an independent, pure Rust implementation of the geometry processing in [*Meschers: Geometry Processing of Impossible Objects*](https://anadodik.github.io/publication/meschers/) by Ana Dodik et al. (SIGGRAPH 2025). The library and CLI run on a headless CPU. The implementation covers the forward geometry and rendering pipeline and excludes inverse rendering and neural optimization.

## Quick start

Use Rust 1.95 or later with Cargo. Run the commands from the repository root.

```sh
git clone https://github.com/ReuHomi/meschers.git
cd meschers
cargo build --workspace --release --locked
target/release/mescher-cli inspect penrose
target/release/mescher-cli render penrose -o triangle.png
target/release/mescher-cli render torus --wire -o torus.svg
```

To reproduce the distance plot, refine the mesh before solving the heat equation.

```sh
target/release/mescher-cli subdivide penrose --levels 3 -o fine.json
target/release/mescher-cli render fine.json --field geodesic --source 0 -o distance.png
target/release/mescher-cli geodesic fine.json --source 0 -o distances.csv
```

## Can the surface close in 3D?

| [Possible torus](assets/torus.png) | [Impossible triangle](assets/wire.svg) |
|:---:|:---:|
| ![Tilted torus](assets/torus.png) | ![Triangulation of the Penrose beams](assets/wire.svg) |

Both surfaces have genus one. A hole gives a loop somewhere to go. Whether the depth changes cancel around that loop decides the result.

| Input | Vertices / edges / faces | Maximum face residual | Harmonic norm | Classification |
| --- | ---: | ---: | ---: | --- |
| `torus` | 640 / 1,920 / 1,280 | 2.78e−17 | 4.70e−14 | Possible |
| `penrose` | 60 / 180 / 120 | 6.66e−16 | 7.04334 | Impossible |
| [Cut ramp after welding](examples/cut.obj) | 8 / 16 / 8 | 2.22e−16 | 3.53162 | Impossible |

These are measurements from the Linux build with a classification threshold of 1e−9. See [the cut experiment](GUIDE.md#join-a-cut) to change the result by opening a seam.

## Move the light

| Upper left | Right | Below |
|:---:|:---:|:---:|
| ![Bright left beam](assets/penrose.png) | ![Bright right beam](assets/east.png) | ![Bright bottom beam](assets/below.png) |

The camera stays fixed. Each local triangle has an oriented normal, so a directional light can reach all three beams without a global depth map.

```sh
target/release/mescher-cli render penrose --light=1,0.1,0.4 -o east.png
target/release/mescher-cli render penrose --light=-0.2,-1,0.65 -o below.png
```

## Round the corners

| Screen only | Depth only | Both |
|:---:|:---:|:---:|
| ![Rounded silhouette](assets/screen.png) | ![Straight silhouette with softened highlights](assets/depth.png) | ![Rounded beams and softened highlights](assets/both.png) |

Look at the flat tip of the middle triangle. Smoothing the depth changes how the beam catches light while leaving the outline intact. The three runs use the same input mesh and time step.

```sh
target/release/mescher-cli smooth fine.json --both --time 0.09 -o rounded.json
target/release/mescher-cli render rounded.json -o rounded.png
```

## How it works

The [core library](core/src) stores screen coordinates at vertices and signed depth differences $\zeta$ on oriented edges. Each face must close, $d_{12}\zeta=0$. The Hodge decomposition separates a global potential from a harmonic remainder,

$$\zeta = d_{01}z + \omega.$$

A globally consistent depth exists when $\omega$ vanishes. The CLI compares its Euclidean norm with a tolerance. Local triangle areas and angles suffice for cotangent weights, heat diffusion and a finite-element gradient. A separate depth graph orders overlapping triangles for the software renderer.

The [research notes](RESEARCH.md) explain the interpretation of Equation 6, the metric used to test harmonic preservation and the limits of depth sorting.

## Reproduce the results

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo run --release --locked -p mescher --example gallery -- target/gallery
```

The [gallery program](core/examples/gallery.rs) generates the nine PNGs. The [guide](GUIDE.md) covers SVG, JSON, OBJ seams and scalar export. See [attribution](ATTRIBUTION.md) for the paper, its license and dependency notes.
