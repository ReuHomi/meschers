# User guide

[Overview](README.md) · [Mathematics](RESEARCH.md) · [Paper](docs/Meschers.pdf)

Build with `cargo build --workspace --locked --release`. The examples below use the executable in `target/release`. Each command runs locally and replaces its output file. Choose an existing output directory.

## Inputs and units

Give any command a preset name (`torus` or `penrose`), a triangular OBJ path ending in `.obj`, or the path of a saved JSON mesh. The coordinate system has x rightward, y upward and positive z toward the viewer. Distances use the input length unit. Diffusion and smoothing times use its square. CLI vertex IDs start at zero.

```sh
target/release/mescher-cli --help
target/release/mescher-cli inspect torus --epsilon 1e-9
target/release/mescher-cli project penrose -o triangle.json
target/release/mescher-cli render triangle.json --size 600 --wire -o wire.svg
```

`inspect` prints vertex, edge, face and depth-graph arc counts, the largest absolute face closure error and the Euclidean harmonic norm. The test is strict. A norm equal to the threshold is classified as impossible. Adjust the absolute tolerance if you rescale the input.

## Join a cut

[cut.obj](examples/cut.obj) is a strip with a square hole. The first pair of vertices has depth 0. The last pair projects to the same two points and ends at 4 and 4.2. Welding gives two inconsistent measurements of one edge. The importer averages those measurements and projects the whole field back onto the closed subspace.

```sh
target/release/mescher-cli project examples/cut.obj -o ramp.json
target/release/mescher-cli inspect ramp.json
target/release/mescher-cli render ramp.json --wire -o ramp.svg
```

Add the comment `# no-weld` to a copy of the OBJ to keep the cut open. The result changes from 8 vertices and an impossible loop to 10 vertices and a possible strip. To choose individual seam pairs, put the following lines after the vertices. Any explicit pair disables automatic welding.

```obj
# weld 1 9
# weld 2 10
```

OBJ indices start at one. Negative indices are relative to the most recent vertex. The importer reads `v x y z` and triangular `f` records and ignores texture and normal suffixes. Triangulate polygons and remove unused vertices first. Faces must have compatible winding and a single fan at each vertex. Automatic pairing uses opposite boundary edges with exactly matching projected endpoints. Use explicit pairs when several sheets coincide. Floating-point near matches require correction in the input.

## Refine, smooth and measure

```sh
target/release/mescher-cli subdivide penrose --levels 3 -o fine.json
target/release/mescher-cli smooth fine.json --screen --time 0.09 -o screen.json
target/release/mescher-cli smooth fine.json --depth --time 0.09 -o depth.json
target/release/mescher-cli smooth fine.json --both --time 0.09 -o both.json
target/release/mescher-cli geodesic fine.json --source 0 -o values.csv
target/release/mescher-cli render fine.json --field heat --source 0 --time 1.8 -o heat.png
target/release/mescher-cli render fine.json --field geodesic --source 0 -o distance.png
```

Each level creates four faces per input face and retains old vertex IDs. The CLI limits subdivision to one million output faces. Smooth defaults to both coordinates and depth with a time step of 0.05. One command performs one implicit step. The two harmonic norms it reports use the input metric. A later `inspect` builds a fresh metric from the output.

The CSV contains `vertex,distance,heat`. Both fields use the same source and time step, which defaults to the squared mean edge length. A single-source distance query requires a connected mesh. Heat can diffuse on disconnected inputs. Images normalize each field by its positive maximum. Read the CSV for quantitative comparisons.

## Render

The extension selects PNG or SVG. Use `--size` from 16 through 4096 for the square canvas and `--wire` for visible edges. PNG uses four coverage samples per pixel and interpolates vertex scalars. SVG assigns each triangle its centroid color. Specify a direction toward the light with `--light=X,Y,Z`. A zero vector is invalid. The light affects shading and leaves the geometry unchanged.

## JSON and visibility

[penrose.json](penrose.json) is a complete example. The arrays below use zero-based indices.

| Key | Meaning |
| --- | --- |
| `xy` | One pair of screen coordinates per vertex |
| `faces` | Oriented triples of vertex IDs |
| `zeta` | One signed depth per unique edge, from lower to higher vertex ID |
| `behind` | Pairs of face IDs in back-to-front order |
| `charts` | Optional per-face depth origins and a repeat period for preset visibility updates |

Edges are numbered on first encounter while scanning faces in file order and traversing each triangle as AB, BC, CA. Reordering the face array requires remapping edge values, chart entries and depth relations. Editing `behind` can change visibility independently of the integrability test. A cycle returns the blocked face IDs. If two faces exchange order inside an overlap, cut them along the intersection before importing again.
