"""Provenance: merged CamCraft PRs listed in #4861, guide batch 4."""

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


class Release029Batch4(unittest.TestCase):
    def facts(self, text, *facts):
        for fact in facts:
            with self.subTest(fact=fact):
                self.assertIn(fact, text)

    def test_4490_the_menu_bar_lists_the_ribbon_commands(self):
        text = section("getting-started/first-run.md", "The window")
        self.facts(text, "**The menu bar**",
                   "File, Edit, Setup, Operation, Inspect and View",
                   "same label, shortcut and enabled rule",
                   "Copy, Paste, Quit and Toggle projection")

    def test_4492_a_side_pane_folds_to_a_title_chip(self):
        text = section("getting-started/first-run.md", "Fold a pane")
        self.facts(text, "28 points wide", "title chip", "Click the chip",
                   "top-over-bottom pane folds to its tab bar",
                   "separator drag", "viewport never folds",
                   "saved panel setup", "View > Reset layout")

    def test_4507_a_short_folded_chip_keeps_the_state(self):
        text = section("getting-started/first-run.md", "Fold a pane")
        self.facts(text, "number of toolpath warnings", "glyph alone",
                   "warning bar", "text stays in the tooltip",
                   "Needs regenerate")

    def test_4501_the_generic_editor_refuses_a_hidden_body_gauge_edit(self):
        text = section("set-up/tools.md", "Tool components and stacks")
        self.facts(text, "generic component editor refuses a gauge length edit",
                   "wider hidden body",
                   "never draws the library body over wider steel",
                   "one undo step")

    def test_4502_one_settings_window_holds_the_display_choices(self):
        text = section("getting-started/first-run.md", "The Settings window")
        self.facts(text, "**Settings** button", "**File > Settings\u2026**",
                   "**Appearance:**", "colour-vision", "**Graphics:**",
                   "**Graphics device:**", "**Updates:**",
                   "Reset to defaults", "Line width and anti-aliasing are in Settings")

    def test_4504_face_to_size_sets_stock_and_a_face_in_one_step(self):
        text = section("set-up/setups.md", "Face to size")
        self.facts(text, "**Face to size** group", "**Add face to size**",
                   "**Set the stock to this box**", "**Top Z**", "**Final Z**",
                   "one undo step", "fixed world heights", "`face_to_size`")

    def test_4505_an_open_contour_takes_its_natural_endpoint_as_a_start(self):
        text = section("operations/operations-2d.md", "2D Contour")
        self.facts(text, "**start point** pick",
                   "natural centerline endpoint",
                   "climb cut starts from the first stored point",
                   "neither shifts, trims nor reverses",
                   "Every automatic move stays the same", "refused by name")


if __name__ == "__main__":
    unittest.main()
