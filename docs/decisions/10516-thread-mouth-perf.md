## #10516 - Cache connected mouth components and track dirty ends in thread wall verification

**What was decided.**
- Split `own_mouth` and `opens` out of `crates/sim/src/verify/thread_wall.rs` into a private sibling module `crates/sim/src/verify/thread_mouth.rs` (`MouthCache`).
- Separate the BFS walk of walkable mouth faces (`sloped || sliver`) from per-face height checks (`foot.0`). Each connected walkable component is walked once and cached with an exact `foot.1` invariance interval `[walk_lo, walk_hi]` (covering both `sloped` thresholds on component/boundary faces and `top_z`), so minor floating-point or mesh-rounding radius differences across corners reuse the same walk without changing any boolean decision.
- Cache component evaluation verdicts per `(foot.0.to_bits(), [r_lo, r_hi])` (tightened by the `feet` radius band `2.0 * ROUND_TOL`, and pinned to exact `r0_bits` when any of the 16 side buckets has no foot corner). Store the effective `top` inside each cached `Verdict` so rounds that end in a level face before 27 degrees (`ends_level`) keep the exact same height cap on cache hits.
- Compose non-walkable `from` faces from their adjacent cached components without re-walking them, with exact fast exits for small edge breaks and `top_z.is_finite() && high > top + PLANE_TOL`.
- Replace `own_mouth`'s repeated full-list `retain` loop with a `VecDeque` worklist keyed by vertex so a refused face is re-checked only when its best `end` actually changes (at most 3 times per face, since each vertex is inserted into `ends` at most once).
- Add a `#[cfg(test)]` visit counter (`reset_opens_visits` / `take_opens_visits`) and a pinning test `a_fine_m12_mouth_under_a_drafted_wall_visits_each_face_bounded_times` in `crates/sim/src/verify/thread_bore_grant_law_tests.rs` checking M12 with a 0.08 mm round under a drafted wall (96 corners) in 24 and 120 rings across 90/28 degrees, 2/0.5 degree draft, and through/blind bores.

**Why.**
- On `main` (`52576405f9`), `opens` re-walked the entire connected mouth surface for every steep (`foot` / `loose` / tall) face, and `own_mouth` re-checked every refused face on every pass whenever any other face was granted.
- Baseline visit counts on `main` (M12, 0.08 mm round, 96 corners):
  - `90 deg, draft 2 deg, through/blind`: `n=6`: 258,048 (224.00/face), `n=12`: 958,464 (416.00/face), `n=24`: 2,764,800 (600.00/face).
  - `28 deg, draft 2 deg, through/blind`: `n=6`: 1,806,336 (1,568.00/face), `n=12`: 1,437,696 (624.00/face), `n=24`: 5,529,600 (1,200.00/face).
  - `90 deg, draft 0.5 deg, through/blind`: `n=6`: 110,784 (96.17/face), `n=12`: 663,744 (288.08/face), `n=24`: 2,212,032 (480.04/face).
  - `28 deg, draft 0.5 deg, through/blind`: `n=6`: 1,327,104 (1,152.00/face), `n=12`: 884,736 (384.00/face), `n=24`: 4,423,680 (960.00/face).
- After the fix, all 8 combinations at both `n=24` and `n=120` finish in ~1.05 s total with constant visits per mouth face and identical granted-facet counts:
  - `90 deg / 28 deg, draft 2 deg` and `90 deg, draft 0.5 deg`: `n=24`: 4,800 (1.04/face), `n=120`: 23,232 (1.01/face).
  - `28 deg, draft 0.5 deg`: `n=24`: 4,608 (1.00/face), `n=120`: 23,040 (1.00/face).

**What was considered and dropped.**
- Keying the component cache by `(face, foot.0.to_bits(), foot.1.to_bits())`: rejected because `own_walls` assigns a slightly different `foot.0` and `foot.1` to each vertical-ish ring of a fine round (`up <= WALL_NZ`), which caused one full re-walk per ring (e.g., 25 walks at `n=120` for 28 deg) and 96 re-walks for non-walkable drafted wall faces touching the round at 0.5 deg draft.
- Relaxing or approximating the circle check for fine rounds: rejected because verdicts must stay identical (Prime Directive).

**Cost to change later.**
- Localized to `crates/sim/src/verify/thread_mouth.rs`. If `opens` grows new predicates depending on `foot.1`, those predicates must also tighten `walk_lo..=walk_hi` or `r_lo..=r_hi` (or pin to `r0_bits`).
