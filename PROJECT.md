# What Meschers is for

**Meschers lets you measure, edit and light a surface when its local shape makes sense but its depth cannot be made consistent around a loop.** It also works on ordinary surfaces. The central design choice is to store three kinds of information independently.

| Question | Data | An edit you can make |
| --- | --- | --- |
| Where can I travel on the surface? | Vertex and face connectivity | Cut a seam or refine an edge |
| What is the local shape? | Screen coordinates and signed depth changes | Diffuse heat or smooth a crease |
| What can I see from here? | Camera projection and face ordering | Put one strip above another at a crossing |

A path can pass through a screen crossing without jumping to the other strip. Conversely, an object can have an ordinary depth potential and still need a deliberate drawing order. The [weave example](GUIDE.md#change-one-crossing) demonstrates both properties.

## Pick a workflow

| Audience | Start here | Keep as the source of truth | Check the result |
| --- | --- | --- | --- |
| Geometry research | [Inspect a loop](GUIDE.md#find-a-depth-contradiction) and export distance CSV | JSON mesh, solver time and tolerance | Check closure, periods and source distance separately |
| Illustration and visual perception | Compare [two crossing orders](GUIDE.md#change-one-crossing) with fixed lighting | JSON with explicit face constraints | Only the selected overlap should change |
| 3D content creation | [Export both OBJs](GUIDE.md#export-a-conventional-mesh) and orbit them in a viewer | Original JSON plus the chosen seam | Inspect the opening or the changed normals |
| Teaching | Compare an open ramp, a welded ramp and a torus | [Small OBJ fixture](examples/cut.obj) | Explain why a hole alone cannot predict impossibility |
| Rust applications | [Construct from indexed data](GUIDE.md#embed-the-library) and render to a byte buffer | Validated Mescher in memory | Run the same numerical checks as the CLI |
| Batch processing | Capture one JSON report per input and check process status | Original files and the exact executable version | Keep invalid input, unsortable visibility and impossible depth as distinct outcomes |

## Design rules

1. Preserve the input. A conversion that changes connectivity or depth must ask the caller which to change. Save derived outputs separately.
2. Make claims testable. A loop gives a concrete witness, a residual measures a local error and a harmonic norm summarizes global consistency. Each answers a different question.
3. Keep geometry usable without a viewer. Every numerical operation runs on a CPU with no display, graphics context or external process. The library accepts indexed meshes and oriented edge data directly.
4. Treat visibility as view-dependent. Keep the original camera for a mescher. Orbit an exported conventional mesh when you need another view. Neither OBJ mode preserves all the information in the source.
5. Keep scientific controls visible. Record the source vertex, time, tolerance, mesh resolution and shading mode. Fix the metric when comparing harmonic representatives.

## Proposed work after 0.2

These are proposals. Each stage has a concrete check before it becomes part of the supported workflow.

| Priority | User problem | Proposed change | Acceptance check |
| --- | --- | --- | --- |
| 1. Interchange | A topology edit can invalidate numeric face IDs and edge ordering. | Version the JSON schema, add stable element IDs, units and migration for current files. Publish a small compatibility corpus. | Every existing fixture migrates with the same periods, winding and visibility constraints. Corrupt references produce an element ID and a reason. |
| 2. Repeated queries | Repeated source changes rebuild the same sparse factors. | Expose a reusable solve context keyed by topology, metric and time. Benchmark assembly, factorization, solve time and peak memory separately. | Compare 100 source queries on three refinement levels with the uncached path within 1e−9. Verify invalidation after edits and report speed and memory before choosing defaults. |
| 3. Authoring | Selecting seam edges and groups by index is difficult for artists. | Add a Rust viewer with picking, a trace of the witness loop, side-by-side embeddings, undo and a saved edit history. Keep the CLI as the replay path. | A user can open the ramp, trace its period, edit one crossing and reproduce the saved view from a clean CLI session. |
| 4. Deployment | Reuse in a design tool or engine requires explicit packaging and compatibility guarantees. | Test Linux, macOS and Windows. Evaluate a WebAssembly build with an in-memory interface. Collect dependency notices and review packaging before shipping binaries. | Run the same fixture suite on every supported target, publish compatibility results and document memory limits and distribution terms. |
| 5. Research | A single witness does not characterize every independent loop. | Add a cycle basis and period editing, then evaluate a CPU inverse-rendering experiment separately. | Recover two independent prescribed periods on a synthetic surface. Require local closure and independent held-out lighting checks for reconstruction experiments. |

## Boundaries

The current model assumes an oriented manifold triangle mesh, possibly with boundary, and an orthographic camera. A possible classification means a global depth potential exists within tolerance. It says nothing about self-intersection, manufacture, printability or perceptual plausibility. Scalar values from the heat method approximate surface distance. Overlaid ribbons can remain disconnected. A visibility override does not create physical contact.

[Run the examples](GUIDE.md) · [Read the equations](RESEARCH.md) · [Inspect the tests](core/tests)
