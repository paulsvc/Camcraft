## #10521 - Read the way straight down to the first point beside a standing B table

**What was decided.** On an A head over a B table, when a post writes A alone
(does not call `chainAngles`) and declares `rotariesBeforeTraverse = true` (turns
the head at the safe Z before moving to X/Y and going straight down to the first
point), the post gate now also reads that straight-down move against every
fixture (and the machine table), with the head at its first angle and the table
standing at zero.

- `post::dialect::ScriptVoice` gains `rotaries_first` (read in the same load of
  the script as `work`, `tip_control` and `joints`).
- `posting_standing_way_down` runs inside `GateProblemKind::Fixture` (and
  `fixture_findings`) for every mill operation whose first move leans within the
  YZ plane.
- The first point is `first.to` for a rapid and `first.from` for a cutting move,
  matching `xyFirst` / `startXY` in the saved Haas and Tormach scripts.
- Each fixture box (with its closed mesh when unique) is swept individually via
  `fixture_struck::hits_beside_a_standing_table`, using `WayOut` and the same
  tool/holder/neck/spindle-nose stack (`operation::tilted_retract::cutter_of`),
  so a refusal names the struck fixture(s) directly.
- This applies to every tilted angle in the YZ plane (A 60, A 120, A 163), not
  only past A 90, because neither `tilted_retract::by_joints` nor
  `tilted_retract::standing` reads the way straight down.

**Why.** Saved Haas and Tormach scripts from before #9901 turn A at the safe Z,
rapid to X/Y, and drop straight down to the first point with the head tilted.
A clamp over the first point (or hit by the spindle nose on the way down, as in
job 2816 from the #10326 audit) was struck and posted with no message.

**Considered and dropped.**

- Checking only past A 90 (`up_at_end != UP`). At A 60 the joint solver agrees
  that the table stands at zero, yet nothing reads the straight-down move to the
  first point; the issue pins both A 60 and A 120.
- Returning `Warning::TiltedRetract` without naming the clamp. The issue
  requires the refusal to name the struck clamp, and `TiltedRetract` formats as
  `"the Z retract after move ..."` for the way out.
- Checking posts that turn the head on the way down (Fanuc, Doosan DNM). Those
  write joint angles under tool tip control and do not declare
  `rotariesBeforeTraverse`.

**Limits that stay.**

- Only fixtures (and the machine table) are read on this way down, not the part
  or the stock.
- Only posts that declare `rotariesBeforeTraverse = true` are read here; a
  custom script that turns the head at the safe Z without declaring it is not
  distinguished from one that turns on the way down.

**Cost to change later.** Low: `posting_standing_way_down.rs`, one field on
`ScriptVoice`, and two calls in `posting.rs`.
