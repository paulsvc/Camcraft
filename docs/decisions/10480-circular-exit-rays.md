## #10480 - Circular: route one-ring exit retries clear of lead-outs and keep unsafe wall-ring plunges refused

**Decided:**

- On a one-ring flat Circular retry (`disk.rings == 1 && disk.exit == ExitLink::Lift`, entered only after the default path fails `reach`'s crossing check):
  - **Case 1 (Plunge entry):** `descent_pass_room::radial_dive` places the plunge point radially inward from the ring start along the start ray (at `1.15 * wall_margin`, clamped to the ring radius, only when `disc_clears` and `links_to` both hold). The dive link stays on the start ray and avoids crossing a radial lead-out on a nearby exit ray.
  - **Case 2 (opposite-sense Helix entry):** `circular_flat::plan_helix` tightens the internal S-turn target from `rho - (0.5 * stepover).min(r)` to `(rho - 0.015).clamp(lo, hi)` so the tangent half-circle stays close to the start ray and clears a lead-out just behind it.
- Paths without an exit point, and one-ring paths that already clear the crossing check on the first try, are unchanged byte for byte. No new field was added to `CircularDisk`, the crossing law (`verify_crossed_pairs` at `ARC_FIT_TOL = 0.01`) is unchanged, and the user's lead-out length is unchanged.
- **Cases intentionally kept refused by name** (never plunging onto uncut stock on the finished wall ring):
  - **Case 3 (multi-ring, Inside first, lead-out 1.96–1.99 on stepover 2.0):** the remaining gap between the inner ring and the lead-out end is below `MIN_GAP` (0.05 mm); at 1.99 the 0.01 mm gap equals the verifier's crossing tolerance, so no in-plane circle clears both with margin.
  - **Case 4 (two rings, Inside first, entry helix/plunge blocking the turn link):** `circular_turn::arcs` builds same-sense tangent arcs turning at least `PI`, which cross the entry arc on some exit rays. Lifting would plunge beside uncut stock on the finished wall ring, so those exit rays remain refused with `the exit point (`.
  - **Note 1 (Inside first, start + exit, stepover < 0.05 mm):** non-opposite exit rays stay refused by name (`MIN_GAP = 0.05`), while an exit point alone turns the ring plan and still posts.
- **Note 2 (test gap):** added `outside_first_with_uncut_middle_makes_each_exit_ray` (Outside first, Plunge, start ray 90°, 6 mm cutter, ring radius 3.9, stepover 2.0, 128 exit rays).
- **Note 3 (`dive_link`):** `descent_dive::link_at_depth` now returns `bool` (`true` when a planar feed link was emitted, `false` when it lifted for a second dive), and `dive_link` returns `link_at_depth(...).then_some(d)` so `Cuts` never records a planar feed that the tool did not make.
- Updated `circular_exit_edges::the_words_of_a_refusal_fit_the_lead_out` to use `rc = 7.0`, `lead_out = 1.99`, `start = 90°` because the old one-ring `lead_out = 0.9` fixture now generates cleanly on every ray.
- Overlap note: open draft PRs `#10577` and `#10593` also touch Circular exit handling for `lead_out > stepover` (`#10522`/`#10474`). This PR does not modify `circular_picks.rs`, `circular_exit.rs`, or `offset_pick_rows.rs`, and `the_words_of_a_refusal_fit_the_lead_out` is at line 222 of `circular_exit_edges.rs` (separate from `#10577`'s append at line 326).

**Why:**

On `main` (`52576405f9`), a one-ring flat Circular with a start and exit point failed 384/8192 ray pairs for Plunge (`lead_out = 0.9`) and 256/8192 ray pairs for opposite-sense Helix (`lead_out = 0.5`). Routing only the `ExitLink::Lift` retry clears every single pair in both matrices without changing any passing path, golden file, crossing law, or lead-out length.

**Considered and dropped:**

- Always using radial dive or tight S-turn on the first pass: would change existing passing paths unnecessarily.
- Adding a new field to `CircularDisk`: unnecessary because `disk.rings == 1 && disk.exit == ExitLink::Lift` already identifies a one-ring exit retry.
- Adding opposite-sense inflection S-turns in `circular_turn::arcs`: breaks the same-sense / `>= PI` turn invariant tested in `circular_turn::tests` and would remove the refusal coverage in `circular_exit_edges::a_link_that_crosses_the_way_down_never_plunges_on_the_wall`.
- Loosening `MIN_GAP` or `verify_crossed_pairs`: rejected by the Prime Directive and #10480.

**Cost to change later:**

Small and localized: `descent_pass_room.rs` (`radial_dive`), `descent_dive.rs` (1-line call + `link_at_depth` bool return), `circular_flat.rs` (`target` in `plan_helix`). No stored field or file format changes.
