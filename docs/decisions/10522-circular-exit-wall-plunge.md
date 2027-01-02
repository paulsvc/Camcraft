## #10522 - Circular, Inside first: refuse exit-point turn links that fall back to a wall plunge

**Decided:**

1. **`UNCUT_STOCK` on a turn link (`crates/motion/src/machining2d/circular_flat.rs`):** When a non-plain turn link to the exit ring fails the cleared-column swath check (`UNCUT_STOCK`), call `circular_turn::note_plunge` before returning `Err(UNCUT_STOCK)` (matching `CROSSES_CUT`), so `circular_picks::reach` refuses the exit point by name instead of lifting and plunging onto uncut stock on the finished wall ring.
2. **`TOO_LONG` on a turn link (`crates/motion/src/machining2d/circular_flat.rs`):** When a non-plain turn link exceeds `max_stay_down` (`TOO_LONG`) while the plain half-circle link between the two rings (`0.5 * PI * (r1 + r2)`) fits within `max_stay_down`, call `circular_turn::note_plunge` before returning `Err(TOO_LONG)`. When the plain link also exceeds `max_stay_down` (e.g. limit 10 mm on radii 5 and 7 mm), keep lifting as without an exit point.
   - This updates `a_link_over_the_stay_down_limit_lifts_to_the_exit_ray` (renamed `a_link_over_the_stay_down_limit_refuses_a_wall_plunge` in `crates/motion/tests/holes/circular_picks.rs`), whose limit 19 mm is above the plain link length `6 * PI` (~18.85 mm).
3. **Turned work frame lead-out crossing (`crates/motion/src/machining2d/circular_picks.rs`):** Add `lead_out_crosses_ring(p)` to `clear` in `circular_picks::reach`: an Inside-first flat Circular with at least two rings (`rc > stepover`) and a perpendicular lead-out with `stepover < length <= rc + 1e-9` crosses the inner ring directly, closing the floating-point gap where the lead-out hits the inner ring's arc joint with `orient == 0.0` before work-frame rotation and flips nonzero after rotation.
4. **Two texts:**
   - In `circular_picks::crossing_words`, when `lead_out >= stepover`, list `"make the lead-out shorter than the stepover"` before `"move the exit point"`.
   - In `crates/ui/src/egui_app/offset_pick_rows.rs`, update the Circular Exit row help to name a point `"that cannot be reached without a crossing cut (as with a lead-out longer than the stepover)"`.

**Why:**

- On Job 1 (stepover 2.7 mm = 0.9 x tool radius), a turn link failing `UNCUT_STOCK` silently lifted and plunged onto the finished wall ring across all 16 exit rays, while the start-alone job stayed down.
- On Job 2 (limit 25 mm, plain link 18.85 mm), the longer turn link hit `TOO_LONG` and silently plunged 8 mm deep on the finished wall ring.
- On Job 3 (turned work frame `-23.786°`, exit ray `182.528°`, lead-out `4.64 mm`, stepover `3 mm`), the lead-out passed through the inner ring's arc joint with `orient == 0.0` in `W_gen` and `2.1e-15` after rotation, so the post held the job with crossed moves instead of the planner refusing the exit point by name.
- Putting the shorter lead-out fix first matches the actual cause when `lead_out >= stepover`, and the Exit row help now covers non-lead-out refusals.

**Considered and dropped:**

- Adding chord tolerance to `column_cleared` for `UNCUT_STOCK`: loosens a cleared-column safety check.
- Keeping the wall plunge lift for `TOO_LONG` when the plain link stays down: allows an avoidable full-depth plunge on the finished wall ring.
- Checking `lead_out >= stepover` in `lead_out_crosses_ring`: a lead-out equal to `stepover` ends on the inner ring rather than crossing past it; `length > stepover` matches the geometric crossing.
- Changing the crossing predicate or `CROSSING_TOUCH`: would loosen law (a) for all operations.

**Cost to change later:** `circular_flat.rs`, `circular_picks.rs`, and `offset_pick_rows.rs`. No stored field, file format, or path without an exit point changes.
