# What Meschers is for

**Meschers is for people who study the paper [*Meschers: Geometry Processing of Impossible Objects*](https://doi.org/10.1145/3731422) and want to run, check and change its geometry.** They are students and researchers in geometry processing, graphics and visual perception. They can use a browser demo, a command line or a Rust library. They do not need a GPU or a display.

The project has one job: **make each forward result in the paper something you can reproduce, measure and question.**

## What you can do with it

| Question | Start here | What you get |
| --- | --- | --- |
| Is this surface impossible, and where? | [Inspect a loop](GUIDE.md#find-a-depth-contradiction) | A harmonic norm, and a closed walk with its depth change |
| Is it only the Penrose triangle? | [Compare the presets](GUIDE.md#presets) | Four impossible solids that use the same code |
| How far apart are two points on it? | [Export distances](GUIDE.md#refine-smooth-and-measure) | One CSV row for each vertex |
| What do a cut and a bend change? | [Export both OBJs](GUIDE.md#export-a-conventional-mesh) | Two conventional meshes to compare with the source |
| Does the depth order decide impossibility? | [Change one crossing](GUIDE.md#change-one-crossing) | A new drawing with the same depth data |

The last row is important. A mescher stores three independent things: connectivity, local shape and drawing order. The weave has a consistent depth, but its drawing order cannot be a stack of whole ribbons. The Penrose triangle is the opposite case. Its depth is inconsistent.

## Not a goal now

- **A drawing or modeling tool.** You cannot pick edges or paint a depth period. To make a new object, write an OBJ with a cut or call the library.
- **A 3D asset pipeline.** OBJ export is there to compare representations. It has no materials or textures.
- **Inverse rendering and neural optimization.** The paper covers inverse rendering. This implementation does not.
- **A stable file format or packaged binaries.** The JSON format can change between versions.

You can use the project for these tasks, but they do not set its priorities.

## Design rules

1. Preserve the input. If a conversion must change connectivity or depth, the caller selects which one. Save the result separately.
2. Make claims testable. A loop is a witness, a residual is a local error and a harmonic norm is a global summary. Do not use one in place of another.
3. Run without a viewer. Every numerical operation runs on a CPU with no graphics context.
4. Treat visibility as view-dependent. The camera of a mescher is fixed. Export a conventional mesh to see another view.
5. Record the controls. Keep the source vertex, time, tolerance and mesh resolution with each result. Use one metric when you compare harmonic parts.

## Next steps

These are proposals. Each one must pass its check before the guide describes it.

| Order | Problem | Change | Check |
| --- | --- | --- | --- |
| 1 | A reader must build the project before they see an impossible object change. | Publish the [browser demo](GUIDE.md#run-the-browser-demo). It lets the reader move the light, reverse a crossing and trace the witness loop. | A person with no installed tools does all three. The numbers agree with the CLI. |
| 2 | Only Linux is tested, and only by hand. | Run the test suite on Linux, macOS and Windows for each change. | All three targets pass the same tests. |
| 3 | One witness loop does not describe every independent loop. | Add a cycle basis, then let the caller set the periods. | Recover two independent, prescribed periods on a synthetic surface. Each face stays closed. |

Stable element IDs, reusable solver factors and an authoring tool can wait until people who use the project ask for them.

## Boundaries

The input must be an oriented manifold triangle mesh. It can have a boundary. The camera is orthographic. "Possible" means that a global depth exists within the tolerance. It does not mean that the surface is free of self-intersection, that you can manufacture it, or that it looks plausible. Heat-method distances are approximations.

[Run the examples](GUIDE.md) · [Read the equations](RESEARCH.md) · [Inspect the tests](core/tests)
