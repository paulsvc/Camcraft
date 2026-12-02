"""Provenance: merged CamCraft PRs listed in #4861, guide batch 3."""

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


class Release029Batch3(unittest.TestCase):
    def facts(self, text, *facts):
        for fact in facts:
            with self.subTest(fact=fact):
                self.assertIn(fact, text)

    def test_4473_rotary_direction_sets_the_posted_angle(self):
        text = section("multi-axis/machines-and-tcp.md",
                       "Rotary direction and the posted angle")
        self.facts(text, "`tool_rh`", "`table_rh`", "opposite signs",
                   "axis's own setting first", "A30", "A-30.",
                   "asymmetric travel window", "byte for byte",
                   "lone-X refusal")

    def test_4474_mazak_probe_labels_are_unique_with_sequence_numbers(self):
        text = section("check-and-post/posting.md", "Controller details")
        self.facts(text, "**Mazak:**", "N9001", "`IF[..]GOTO`",
                   "**Sequence numbers**", "own line", "`GOTO` finds its target",
                   "**First sequence number**", "**Sequence number increment**")

    def test_4475_add_hole_pattern_makes_holes_from_numbers(self):
        text = section("automate/mcp.md", "What an agent can do")
        self.facts(text, "`add_hole_pattern`", "point list",
                   "bolt-hole circle", "`params`", "`spot`", "one undo step",
                   "warning that names it", "10,000 holes",
                   "With no stock and no `top`")

    def test_4477_quick_ops_make_a_stock_profile_by_dimensions(self):
        text = section("set-up/setups.md", "Quick ops")
        self.facts(text, "**Quick op** group", "**Profile shape**",
                   "**Rectangle:**", "**Obround:**", "**Polygon:**",
                   "3 to 1000", "**Across flats**", "**Apply recipe**",
                   "one undo step", "Stale", "`add_quick_op`")

    def test_4481_convert_standalone_tools_to_component_stacks(self):
        text = section("set-up/tools.md", "Tool components and stacks")
        self.facts(text, "**Convert to components\u2026**", "**Same:**",
                   "**Different:**", "**No match:**", "**Convert selected**",
                   "**Refresh**", "`convert_tools_to_components`",
                   "`dry_run: true`")

    def test_4482_duplicate_copies_the_tool_and_its_stack(self):
        text = section("set-up/tools.md", "Create and edit a tool")
        self.facts(text, "**Duplicate**", "`EM (2)`",
                   "next free tool number", "unapplied changes",
                   "`duplicate_tool`")

    def test_4488_edit_operation_refusal_gives_a_corrected_call(self):
        text = section("automate/mcp.md", "Refusals")
        self.facts(text, "Corrected call: edit_operation",
                   "kind wrapper", "nothing runs until you send it")


if __name__ == "__main__":
    unittest.main()
