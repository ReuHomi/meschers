# Meschers

> **Unofficial implementation.** This project is not affiliated with or endorsed by the authors of the [original paper](https://doi.org/10.1145/3731422). See [Credits](#credits).

**How far can you walk uphill before you arrive back at the same point?** Follow the three beams of the Penrose triangle. One circuit takes you back to the same vertex, yet the signed depth changes add up to $5\sqrt{3}$.

[Project goals](PROJECT.md) · [Quick start](#quick-start) · [User guide](GUIDE.md) · [How it works](#how-it-works) · [Research notes](RESEARCH.md) · [Original paper](https://doi.org/10.1145/3731422)

| Local lighting | Heat from one vertex | Distance along the surface |
|:---:|:---:|:---:|
| [![A Penrose triangle with three interlocking beams](assets/penrose.png)](assets/penrose.png) | [![Heat spreads in both directions from the lower left](assets/heat.png)](assets/heat.png) | [![Distance increases from indigo to red along the beams](assets/distance.png)](assets/distance.png) |

All three views come from [one mesh](penrose.json). The first uses 120 triangles. The other two views use 7,680 triangles after three rounds of midpoint subdivision. In the middle, warm colors mark higher temperatures. On the right, they mark points farther from the same source.

This is an unofficial, independent, pure Rust implementation of the geometry processing in [*Meschers: Geometry Processing of Impossible Objects*](https://anadodik.github.io/publication/meschers/) by Ana Dodik et al. (SIGGRAPH 2025). The library and CLI run on a headless CPU. The implementation covers the forward geometry and rendering pipeline and excludes inverse rendering and neural optimization.

**Version 0.2** adds [two ways to export 3D geometry](#take-the-triangle-into-3d), editable crossings and smooth shading. The main branch also has [three more impossible presets](#more-than-one-triangle). The project is for people who study the paper and want to run, check and change its geometry. See [the project goals](PROJECT.md).

## Quick start

To try the objects before you use the command line, [run the browser demo](GUIDE.md#run-the-browser-demo).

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

These are measurements from the Linux build with a classification threshold of 1e−9. Norms near 1e−14 are rounding error and vary with the platform and solver. See [the cut experiment](GUIDE.md#join-a-cut) to change the result by opening a seam.

## More than one triangle

| Four-bar | Hexagon | Stairs |
|:---:|:---:|:---:|
| ![Four beams joined in an impossible trapezoid](assets/fourbar.png) | ![Six beams joined in an impossible hexagon](assets/hexagon.png) | ![Four rounded flights of steps that climb without end](assets/stairs.png) |

The same generator makes all three and the Penrose triangle. It walks a chain of blocks whose end is exactly behind its start on the screen. The stairs climb 16 steps and arrive at the first step again.

```sh
target/release/mescher-cli render fourbar -o fourbar.png
target/release/mescher-cli render hexagon -o hexagon.png
target/release/mescher-cli inspect stairs --witness
```

The [preset table](GUIDE.md#presets) gives the depth period of each one and the commands for the rounded stairs.

## Take the triangle into 3D

| Original projection | Cut · [OBJ](examples/embeddings/cut.obj) | Bent · [OBJ](examples/embeddings/bent.obj) |
|:---:|:---:|:---:|
| ![The three beams meet in the original view](assets/penrose.png) | ![A gap opens in the lower beam](assets/cut.png) | ![The beams stay connected and twist](assets/bent.png) |

The two exported meshes are shown from the same new angle. The cut opens four edges and preserves the shape of every triangle. The bent mesh keeps the original connections and redistributes the depth changes. Orbit either OBJ in a 3D viewer to see the tradeoff.

```sh
target/release/mescher-cli inspect penrose --witness --json
target/release/mescher-cli embed penrose --mode cut --seam 8-9,9-10,10-11,11-8 -o section.obj
target/release/mescher-cli embed penrose --mode bent -o bent.obj
```

The witness is a closed walk with a measured depth change of **8.660254**. On reimport, both OBJs have a harmonic norm below 1e−12. See the [measurements](RESEARCH.md#recovering-conventional-meshes) and [automatic seam selection](GUIDE.md#export-a-conventional-mesh).

## Change what crosses in front

| Alternating weave | Lower ribbon in front |
|:---:|:---:|
| ![Four interwoven ribbons](assets/weave.png) | ![The bottom left crossing is reversed](assets/over.png) |

Only the lower-left crossing changes. Both images use the same 72 vertices, 80 triangles and edge depths. [Edit the face order](GUIDE.md#change-one-crossing) to try it. The four strips have consistent depth potentials, even though one global stacking order for the four entire strips cannot describe the first image.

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

| Flat face normals | Interpolated vertex normals |
|:---:|:---:|
| ![Facets along a curved surface](assets/both.png) | ![Continuous highlights along the same beams](assets/polished.png) |

Add `--smooth` to the **render** command to interpolate the normals. The two images above have identical geometry. This is independent of the **smooth** command that edits the mesh.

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
cargo run --release --locked -p mescher --example study -- target/study
```

The [gallery program](core/examples/gallery.rs) generates the original nine PNGs. The [comparison study](core/examples/study.rs) generates eight more images and both OBJ files. The [guide](GUIDE.md) covers SVG, JSON, OBJ seams and scalar export. See [attribution](ATTRIBUTION.md) for the paper, its license and dependency notes.

## Credits

The mescher representation and the methods implemented here come from this paper:

> Ana Dodik, Isabella Yu, Kartik Chandra, Jonathan Ragan-Kelley, Joshua Tenenbaum, Vincent Sitzmann and Justin Solomon. 2025. *Meschers: Geometry Processing of Impossible Objects*. ACM Transactions on Graphics 44(4), Article 70 (SIGGRAPH 2025). [DOI](https://doi.org/10.1145/3731422) · [Project page](https://anadodik.github.io/publication/meschers/) · [PDF](https://anadodik.github.io/publication/meschers/Meschers.pdf) · [arXiv](https://arxiv.org/abs/2605.14960)

Thank you to the authors for the idea and for a paper clear enough to build from. If you use this code in research, please cite their paper. [CITATION.cff](CITATION.cff) has the metadata. Any mistakes in this implementation are mine.

## License

Copyright 2026 ReuHomi. The code, documentation and generated images in this repository are licensed under the [Apache License 2.0](LICENSE). The paper is a separate work under its own license. Dependencies keep their own licenses, as described in [ATTRIBUTION.md](ATTRIBUTION.md).
