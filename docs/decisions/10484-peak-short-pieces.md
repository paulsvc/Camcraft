## #10484 - True joint distance, overlapping line parts, and real stock outline in `verify::peak`

**Decided.**
1. **`line_off` replaces the fixed `0.5 * tol` allowance in `verify::peak::lines`.** Each joined line carries its true largest deviation from the chord between its first start and last end, measured at both ends of every piece plus the largest joint gap between consecutive pieces (still bounded above by `0.5 * tol`, and rejecting non-finite values or backward pieces). An exact line carries `0.0` instead of `0.005`, leaving the full gouge tolerance for a rapid back beside it (case A).
2. **Consecutive parts cut at `LONGEST` (256 pieces) overlap by `LONGEST / 2` (128 pieces).** When a line reaches `LONGEST` and the next piece continues it (`goes_on`), the next part starts halfway back instead of at the cut seam. A sloped rapid crossing the seam (case B, 332 pieces) is covered by the overlapping part.
3. **`Peaks` reads `cx.stock.or(cx.stock_outline)` instead of `cx.stock.unwrap_or(cx.region)`.** For operations whose region is the authored shape (such as a `Circular` pocket with `SrcRef::Stock` cutting a notch over the edge of a box), `cx.region` is the disk while `cx.stock_outline` is the stock prism footprint. Reading `stock_outline` drops squares in open air outside the stock instead of reporting phantom peaks as `RapidInStock`. When `cx.round_bar` is `None` and both `cx.stock` and `cx.stock_outline` are `None`, `Peaks::of` returns `None` rather than guessing `cx.region`.

**Why.**
- Case A ("A, beside"): an exact 500-piece level line at `Z15` with a rapid at `Y0.010` hit `RapidNotJudged` only because the line discarded half the tolerance (`0.005`) even with zero joint error. Recording the true max joint distance plus gap never claims a cut was nearer or lower than its real pieces, and restores the tolerance for exact lines.
- Case B (332 pieces): cutting at 256 pieces with no overlap left the seam uncovered on a sloped rapid, because `Round::retraces` requires one cut segment to span the whole rapid interval on a slope. Overlapping by `LONGEST / 2` covers the seam with no extra search budget.
- Air beside stock (both the `60 x 60 x 10` D10 R5 notch and the `58.512 x 76.967 x 14.553` D16 R8 retract `12.176` case named for 0.35.0): `Rest::in_stock` falls back to `cx.region`, which is the authored disk for `Circular` with `SrcRef::Stock`. `verify::round_stock` and `verify::wide_reach` already read `cx.stock_outline`; matching them in `verify::peak` fixes both cases without touching any other law.

**Known limit kept (not changed here).**
- **A sloped rapid over a bend/joint of two cuts** (comment 1, item 2: ball R10, cuts `(-10, 0, 10.20) -> (0, 0, 10.00) -> (10, 0, 10.00)`, rapid `(2, 0, 10.00) -> (-2, 0, 10.04)`) still returns `Warning::RapidNotJudged` (held with its own text, never passed silently). Covering a bent multi-cut slope requires proving joint coverage across distinct slopes rather than along one straight line; this case now pins `peak_right_jobs::a_search_that_comes_to_no_end_holds_with_its_own_text` (replacing the fixed 332-piece case).
- **A sloped rapid longer than `LONGEST / 2` pieces** crossing a chunk seam on a line longer than 256 pieces can still fall outside every single part.

**Dropped.**
- Raising `LONGEST` or `max_squares`: larger fixed caps only push the same failure out further.
- Solving multi-cut bent sloped retraces inside this PR: a separate proof from straight-line joining, and `peak.rs` is at 399 lines.
- A new stamp salt: these changes remove needless holds on jobs that `verify::peak` already stamped under `round-end-peak-9658`.

**Cost of a change.** Small: one file in `crates/sim/src/verify/peak.rs`, a doc comment update in `crates/sim/src/verify/types.rs`, and pinning tests in `crates/sim/tests/reach_laws/peak_right_jobs.rs`.
