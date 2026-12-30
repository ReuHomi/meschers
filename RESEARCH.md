# Research notes

[Overview](README.md) · [User guide](GUIDE.md) · [Dodik et al., 2025](https://anadodik.github.io/publication/meschers/Meschers.pdf)

## The two controls

The torus is sampled on a 40 × 16 periodic grid and tilted about the x axis. All its depths come from a global scalar. The [Penrose generator](core/src/input.rs) walks five unit steps along each positive coordinate axis in turn. It keeps the exposed faces of the unit cubes along that walk and identifies vertices modulo the translation (5, 5, 5). Projection along (1, 1, 1) removes that translation from the screen and preserves its length as a depth period. The componentwise sum around a triangle is zero. A winding around the long way carries a depth of ±5√3.

The other impossible presets use the same construction with a different walk. For a walk that ends at a translation $T$, set the camera along $T$ and identify vertices modulo $T$. The screen position then closes and one circuit changes the depth by $\|T\|$. Draper (1978), cited in the paper, describes the Penrose triangle as one of a family of figures. The two beam figures here replace corners of the triangle with more beams.

| Preset | Walk | $T$ | Period |
| --- | --- | --- | ---: |
| `fourbar` | +x 8, +y 5, −x 3, +z 5 | (5, 5, 5) | 5√3 |
| `hexagon` | +x 7, −z 3, +y 7, −x 3, +z 7, −y 3 | (4, 4, 4) | 4√3 |
| `stairs` | +x 5, +y 5, −x 3, −y 3, up 0.25 at each step | (2, 2, 4) | 2√6 |

Each step of the stairs is a column four rises thick. Visibility compares the nearest periodic copies, so the separation of overlapping parts must stay below half a period. Columns six rises thick break this rule for these flights, and the construction stops with a crossing error.

The torus and Penrose presets have the same topology. The difference is detected in the edge data, independently of the renderer. The Euclidean norm of the harmonic vector depends on sampling and can differ from the period along a particular loop.

## Closedness and projection

For an oriented edge from i to j, a row of $D=d_{01}$ contains −1 at i and +1 at j. Each row of $B=d_{12}$ records the three directed signs around a face. Thus $BD=0$. The [OBJ importer](core/src/input.rs) takes differences before welding the seam. Measurements of a shared edge are converted to a common orientation and averaged.

Eliminating the identity block from Equation 4 gives

$$BB^T\lambda = B\zeta',\qquad \zeta=\zeta'-B^T\lambda.$$

This is the unit-weight least-squares projection. A closed connected component contributes one redundant constraint, so one multiplier is fixed there. Components with boundary need no such pin. The [tests](core/tests/geometry.rs) exercise both cases and check orthogonality of the correction.

## Metric and normals

Sections 3.4 and 4.1 describe ordering and normals derived from relative depths. Neither section prints an explicit cross-product formula. Following local integration in Section 3.1, use $p_a=(x_a,y_a,0)$, $p_b=(x_b,y_b,\zeta_{ab})$ and $p_c=(x_c,y_c,\zeta_{ac})$, taking signs from the oriented face. Then

$$q=(p_b-p_a)\times(p_c-p_a),\qquad A_f=\|q\|/2,\qquad n_f=q/\|q\|.$$

The basis gradient at a is $n_f\times(p_c-p_b)/(2A_f)$. Cyclic permutations give the other two columns. The barycentric mass $M$ accumulates one third of each incident area. The diagonal edge star $W$ accumulates half the cotangent opposite each edge. The face star contains inverse areas.

The [sparse operators](core/src/dec.rs) use f64 and the sparse Cholesky factorization from [faer](https://crates.io/crates/faer). With $K=D^TWD$, the zero-form Laplacian is $M^{-1}K$. The full one-form action is $W^{-1} B^T A^{-1} B + D M^{-1}D^T W$. For closed inputs its curl term vanishes. For a nonzero curl and a singular edge star the implementation reports an error. Right triangles can have zero cotangent weights.

## Hodge decomposition and smoothing

Solve $Kz=D^TW\zeta$ with one fixed potential per connected component. Subtract $Dz$ to obtain the harmonic part $\omega$. The tests check both $B\omega=0$ and $D^TW\omega=0$.

Let $H=(M+tK)^{-1}M$. Equation 6 on page 7 labels its result as the updated depth form and prints $\omega_0 + D(Hz-z)$. The quantity inside the parentheses is a **change** in potential. Taking the printed right side as the full update would return only $\omega_0$ at zero time. The preceding paragraph says to smooth the potential and recombine it with the harmonic part. The [implementation](core/src/ops.rs) therefore uses

$$\zeta_1=\zeta_0+D(Hz-z)=\omega_0+DHz.$$

All three coordinates in a joint step use the same input metric. Every closed loop retains its period because the correction is exact. Comparing the two harmonic vectors in this metric tests the preserved component directly. Rebuilding the stars from the edited triangles changes the notion of orthogonality. On the coarse Penrose mesh with depth smoothing at t = 0.05, the fixed-metric norm stays at 7.043335766521. Recomputing with the edited metric gives 6.956735144226. Both classifications are impossible.

## Heat and distance

Set the source vertex to one and the others to zero. Apply $H$ and take the three components of the face gradient. Normalize each nonzero gradient to obtain $g$. The identity $G^TAG=K$ lets the Poisson step use the same stiffness matrix to solve $Kd=-G^TAg$. Shift the resulting potential so the source is zero and clamp negative estimates to zero. This is a heat-method approximation. Refinement, triangle quality and the time step affect accuracy.

The largest entrywise difference between the independently assembled FEM and DEC matrices was 2.67e−15 or less on the torus, Penrose triangle and cut example in the Linux run. To print per-mesh results, run

```sh
cargo test --locked -p mescher --test geometry fem_equals_dec_entry_by_entry -- --nocapture
```

## Visibility and limits

The [depth graph](core/src/dag.rs) is separate from mesh adjacency. A sweep over x intervals filters triangle pairs. Polygon clipping finds positive-area intersections in the image. The difference of affine depths reaches its extrema at vertices of the clipped polygon, so sampling those vertices detects order reversals. A topological sort then gives the painter's order. Indistinguishable depths get no constraint.

All presets except the weave retain local depth origins for visibility and recompute overlaps after smoothing. The impossible presets compare the nearest periodic copies. Imported cut meshes keep their original partial order through smoothing because independently cut pieces can have unrelated depth origins. Large deformations may need new ordering constraints. Subdivision restricts existing relations to overlapping children. Coincident sheets, near-degenerate projections and extreme scales can require manual input cleanup. The screen sweep is quadratic in the worst case.

The [renderer](core/src/render.rs) uses a fixed orthographic camera, flat or interpolated local normals, directional diffuse and specular lighting, and a cool fill. It does not model cast shadows, transparency, inverse rendering or a moving camera.

## A witness for the depth contradiction

The [loop finder](core/src/embed.rs) integrates the signed differences along a breadth-first spanning forest. For an edge from a to b outside that forest, the tree path to a, the edge itself and the reverse tree path from b form a cycle. Cancel the shared prefix of the tree paths. The signed sum is the potential at a plus the edge change minus the potential at b. In exact arithmetic, vanishing on all these fundamental cycles is equivalent to global integrability. The CLI returns the first witness beyond tolerance. It does not optimize length or enumerate a homology basis.

On the original Penrose preset the walk is

```text
0 → 4 → 8 → 12 → 16 → 23 → 28 → 32 → 36 → 40 → 48 → 52 → 56 → 0
```

Its period is 8.660254037844389. The tests independently sum the directed edges and verify the magnitude after refinement and smoothing.

## Recovering conventional meshes

Section 4.6 describes two constructions. The [cut implementation](core/src/embed.rs) propagates face depth origins by breadth-first traversal across uncut edges. The shared endpoint gives the translation needed to align the two local charts. Each connected fan of corners around an original vertex gets one output vertex. A separating cut can introduce independent components, each with its own arbitrary depth origin.

Automatic seam selection extends the user-specified construction in the paper. Retain the traversal forest and split inconsistent adjacencies when the depth mismatch exceeds 1e−9 input units, or 1e−12 of the largest edge depth when that is greater. This heuristic is order dependent and has no minimum-length guarantee. The explicit option rejects a cut that leaves unresolved periods. The bent construction instead uses the potential from the original weighted decomposition and keeps all face indices.

| Penrose experiment | Vertices | Edges | Faces | Harmonic norm on OBJ reimport |
| --- | ---: | ---: | ---: | ---: |
| Original JSON | 60 | 180 | 120 | 7.04334 |
| Explicit four-edge cut | 64 | 184 | 120 | 1.65e−14 |
| Bent | 60 | 180 | 120 | 2.74e−15 |

Both exported meshes admit a depth potential. The cut preserves local edge vectors. The bent mesh changes each signed depth by the negative harmonic component. The [study](core/examples/study.rs) rotates both conventional exports about y by −0.19 radians and then about x by 0.21 radians, fitting each view separately.

## Visibility and shading controls

The weave is an original test case for the distinction in Section 3.4. It has four disconnected strips with individually exact depth fields. Whole-strip ordering would give a cycle. The strips are subdivided at the crossings, so the face constraints admit a topological sort. Reversing one crossing changes the image with exactly the same metric. The global depth test does not ask whether a single 3D arrangement would also realize those visibility overrides.

Section 4.1 and Figure 9 motivate the smooth shading option. Accumulate oriented face cross products at incident vertices, normalize the sums, interpolate in screen barycentric coordinates and renormalize per sample. A vanishing sum falls back to the face normal. The shader preserves silhouette and connectivity. It can soften intentional creases, so flat shading remains the default.
