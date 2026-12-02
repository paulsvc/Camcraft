"""Provenance: merged CamCraft PRs listed in #4861, guide batch 5."""

from pathlib import Path
import re
import unittest


GUIDE = Path(__file__).resolve().parents[1] / "content" / "guide"


def section(page, heading):
    text = (GUIDE / page).read_text()
    marker = f"## {heading}\n"
    assert marker in text, f"Missing guide section: {heading}"
    body = text.split(marker, 1)[1].split("\n## ", 1)[0]
    return re.sub(r"\s+", " ", body)


class Release029Batch5(unittest.TestCase):
    def facts(self, text, *facts):
        for fact in facts:
            with self.subTest(fact=fact):
                self.assertIn(fact, text)

    def test_4510_rename_updates_the_operation_references(self):
        text = section("set-up/tools.md", "Create and edit a tool")
        self.facts(text, "**Name** field renames the tool",
                   "updates each operation that uses", "one undo step",
                   "stops at the first refusal", "control character",
                   "machine reservation", "`rename_tool`")

    def test_4523_the_indexing_arm_writes_the_judged_sign(self):
        text = section("multi-axis/machines-and-tcp.md",
                       "When your control has no TCP")
        self.facts(text, "lone A rotary stated along -X", "judged sign",
                   "machine travel check agree")

    def test_4541_a_positive_tip_offset_keeps_the_open_run_ends_safe(self):
        text = section("operations/operations-2d.md", "2D Chamfer")
        self.facts(text, "positive **Tip offset**", "three rides",
                   "entry and exit caps", "corner height", "tip height",
                   "one constant Z", "shorter than two blend distances",
                   "Tip offset of 0")

    def test_4544_mazak_refuses_a_reverse_spindle_g86(self):
        text = section("check-and-post/posting.md", "Controller details")
        self.facts(text, "**G86** bore with the spindle in reverse", "M4",
                   "restarts the spindle forward",
                   "forward G86 posts as before")

    def test_4545_the_document_preview_passes_the_post_gate(self):
        text = section("automate/mcp.md", "Post scripts")
        self.facts(text, "document preview runs the same post gate",
                   "returns no program", "`ok: false` with no",
                   "groups the streams by machine")

    def test_4546_detect_pockets_finds_a_slot_with_floor_holes(self):
        text = section("automate/mcp.md", "What an agent can do")
        self.facts(text, "`detect_pockets` lists a slot whose floor has holes",
                   "tangent to the slot wall")

    def test_4549_the_break_through_note_names_the_field_and_the_point(self):
        text = section("operations/operations-2d.md", "Drill")
        self.facts(text, "**Break-through**",
                   "Break-through 1.000 mm from the full diameter",
                   "**Break-through from**",
                   "disabled, with the reason on hover",
                   "180 degree drill")


if __name__ == "__main__":
    unittest.main()
