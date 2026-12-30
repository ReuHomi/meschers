# User guide

[Overview](README.md) · [Mathematics](RESEARCH.md) · [Paper](https://anadodik.github.io/publication/meschers/Meschers.pdf)

Build with `cargo build --workspace --locked --release`. The examples below use the executable in `target/release`. Each command runs locally and replaces its output file. Choose an existing output directory.

## Inputs and units

Give any command a preset name (see [Presets](#presets)), a triangular OBJ path ending in `.obj`, or the path of a saved JSON mesh. The coordinate system has x rightward, y upward and positive z toward the viewer. Distances use the input length unit. Diffusion and smoothing times use its square. CLI vertex IDs start at zero.

```sh
target/release/mescher-cli --help
target/release/mescher-cli inspect torus --epsilon 1e-9
target/release/mescher-cli project penrose -o triangle.json
target/release/mescher-cli render triangle.json --size 600 --wire -o wire.svg
```

`inspect` prints vertex, edge, face and depth-graph arc counts, the largest absolute face closure error and the Euclidean harmonic norm. The test is strict. A norm equal to the threshold is classified as impossible. Adjust the absolute tolerance if you rescale the input. The built-in closedness and cut tolerances are absolute up to a largest edge depth of 1,000 and grow in proportion above it.

## Presets

| Name | Shape | Vertices / edges / faces | Depth period | Classification |
| --- | --- | ---: | ---: | --- |
| `penrose` | Triangle of three beams | 60 / 180 / 120 | 5√3 ≈ 8.660 | Impossible |
| `fourbar` | Trapezoid of four beams | 84 / 252 / 168 | 5√3 ≈ 8.660 | Impossible |
| `hexagon` | Hexagon of six beams | 120 / 360 / 240 | 4√3 ≈ 6.928 | Impossible |
| `stairs` | Four flights, 16 steps up | 192 / 576 / 384 | 2√6 ≈ 4.899 | Impossible |
| `torus` | Tilted torus | 640 / 1,920 / 1,280 | none | Possible |
| `weave` | Four separate ribbons | 72 / 148 / 80 | none | Possible |

The sign of a period depends on the direction of the walk. In the flat stairs, the camera cannot see the risers of two flights, and the treads there have one color. Round the steps to see them.

```sh
target/release/mescher-cli subdivide stairs --levels 3 -o stairs.json
target/release/mescher-cli smooth stairs.json --both --time 0.05 -o climb.json
target/release/mescher-cli render climb.json --smooth -o climb.png
```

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

OBJ indices start at one. Negative indices are relative to the most recent vertex. The importer reads `v x y z` and triangular `f` records and ignores texture and normal suffixes. Triangulate polygons and remove unused vertices first. Faces must have compatible winding and a single fan at each vertex. Automatic pairing uses opposite boundary edges with exactly matching projected endpoints. When several sheets share a projected edge, the importer first pairs the copies with equal depths. One remaining pair can differ in depth. The importer rejects any other combination as ambiguous and names an edge. Use explicit pairs in that case. Floating-point near matches require correction in the input.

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

## Find a depth contradiction

```sh
target/release/mescher-cli inspect penrose --witness --json
target/release/mescher-cli inspect torus --witness --json
```

The first result contains a closed walk through vertex IDs and a signed period of about 8.660254. The torus returns a null witness. The witness tests individual loop sums against the requested absolute tolerance. The classifier tests the norm of all harmonic edge values. Near the tolerance, these two tests can disagree. The command exits successfully for either classification. Parse stdout as JSON and handle errors through the exit code and stderr.

To process existing triangle meshes without changing the file, use the OBJ import switches.

```sh
target/release/mescher-cli project examples/cut.obj --no-auto-weld --geometry-only -o open.json
target/release/mescher-cli inspect open.json --json
```

The open ramp has ten vertices and a global depth potential. Explicit weld comments still apply. Geometry-only import skips visibility inference, which is useful for numerical work on faces that cross in projection. The resulting empty graph leaves overlaps unresolved. Use ordinary import or supply ordering constraints for a controlled rendering.

## Export a conventional mesh

```sh
target/release/mescher-cli embed penrose --mode cut -o automatic.obj
target/release/mescher-cli embed penrose --mode cut --seam 8-9,9-10,10-11,11-8 -o section.obj
target/release/mescher-cli embed penrose --mode bent -o bent.obj
target/release/mescher-cli inspect section.obj --json --witness
```

Use **cut** when each local triangle must keep its shape. The optional seam is a list of interior edges, each given by two zero-based source vertex IDs. The four-edge example opens a cross section on the bottom beam of the original Penrose preset. After subdivision, select the new edges along the section. The automatic option chooses a consistent set of cuts and can split more edges than necessary. A supplied seam must remove all nonzero periods.

Use **bent** when you need the same connectivity and projected vertices. It drops the harmonic term. Lengths, areas, normals and shortest paths can change. The output can self-intersect. Both exports write one-based OBJ indices, preserve face order and include a no-weld comment for this importer. No materials, visibility graph or original chart origins travel with OBJ. Keep the JSON for future edits.

## Change one crossing

```sh
target/release/mescher-cli render weave -o before.png
target/release/mescher-cli layer weave --back 40-59 --front 0-19 -o edited.json
target/release/mescher-cli render edited.json -o after.png
```

Groups are comma-separated zero-based face IDs or inclusive ranges. The bottom and top ribbons are 0–19 and 20–39. The left and right ribbons are 40–59 and 60–79. The example moves the bottom ribbon above the left one. Only positive-area overlaps between the selected groups receive new constraints. The command rejects cycles, overlapping group membership and selections with no projected intersection. An explicit edit disables automatic chart-based visibility refresh. Check the order again after large deformations.

## Compare shading

```sh
target/release/mescher-cli render rounded.json --smooth -o polished.png
```

Use the rounded mesh from the [README](README.md#round-the-corners). The render flag interpolates vertex normals without moving vertices. The separate geometry command named `smooth` changes coordinates or depth. SVG samples lighting at triangle centroids, so use a refined mesh for a finer result.

## Run the browser demo

The [demo](web) lets a reader move the light, walk the witness loop and reverse a crossing of the weave. The same Rust library runs in the page as WebAssembly, so its numbers are the numbers of the CLI. **Round the edges** is the same as `subdivide --levels 2`, then `smooth --both --time 0.05`.

```sh
rustup target add wasm32-unknown-unknown
cargo build -p mescher-web --profile web --target wasm32-unknown-unknown --locked
mkdir -p target/web
cp web/index.html target/wasm32-unknown-unknown/web/mescher_web.wasm target/web/
python3 -m http.server --directory target/web
```

Open `http://localhost:8000`. Use a server, because a browser does not load the module from a `file:` address.

## Embed the library

From a neighboring Cargo project use `cargo add --path ../meschers/core`. The library is used directly from source. It has no CLI or display dependency.

```rust
use mescher::{Mescher, Result, render::{Shading, View}};

fn preview(mesh: &Mescher) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    View::default().png_with_shading(mesh, Shading::Smooth, &mut bytes)?;
    Ok(bytes)
}
```

Choose `Mescher::from_triangles` for indexed 3D vertices in camera coordinates with inferred visibility. Choose `Mescher::from_depth_edges` for already closed signed depth changes in arbitrary order. Each edge is supplied once as (from, to, change). For noisy local measurements, use `Mescher::project` with one depth triple per face. It performs the unit-weight repair. Run `cargo doc -p mescher --no-deps` for API details.
