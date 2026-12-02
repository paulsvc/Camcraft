"""Provenance: merged CamCraft PRs listed in #4861, guide batch 2."""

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


class Release029Batch2(unittest.TestCase):
    def facts(self, text, *facts):
        for fact in facts:
            with self.subTest(fact=fact):
                self.assertIn(fact, text)

    def test_4435_makera_z1_and_z1_pro_files_state_their_limits(self):
        text = section("check-and-post/machines.md", "Mill")
        self.facts(text, "**Makera Z1**", "`makera-z1.mch`",
                   "`makera-z1-pro.mch`", "\u00b1200 mm", "\u00b1100 mm",
                   "150 W", "13000 rpm", "M7", "1200 mm/min", "2000 mm/min")
        table = (GUIDE / "check-and-post" / "posting.md").read_text()
        self.assertIn("`makera-z1-pro.mch`", table)

    def test_4443_fluidnc_post_and_the_3040_router(self):
        text = section("check-and-post/machines.md", "Router")
        self.facts(text, "**3040 router (FluidNC)**", "`fluidnc-3040.mch`",
                   "**FluidNC** post", "X 300, Y 400 and Z 70 mm",
                   "6000 to 24000 rpm", "plain moves", "M0",
                   "not verified on a machine", "no machine-Z retract")

    def test_4463_holder_files_import_and_export(self):
        text = section("set-up/tools.md", "Holders and profiles")
        self.facts(text, "**Export\u2026**", "**Import\u2026**",
                   "`.camcomponents`", "user holder", "one undo step",
                   "built-in holder is not exported",
                   "refused by name", "`export_holders`", "`import_holders`")

    def test_4466_preview_flutes_and_the_three_inks(self):
        text = section("set-up/tools.md", "Create and edit a tool")
        self.facts(text, "cuts flutes into each kind", "T-slot",
                   "keyseat", "dovetail", "lollipop", "form mill",
                   "two flutes at a 30 degree helix",
                   "three straight flutes", "`tool_model_flute`",
                   "`tool_model_shank`", "`tool_model_holder`",
                   "96-facet revolve")

    def test_4469_body_diameter_and_largest_diameter(self):
        text = section("set-up/tools.md", "Holders and profiles")
        self.facts(text, "**Body diameter**", "**Largest diameter**",
                   "widest point of the whole outline",
                   "generic component editor", "`edit_user_holder`")

    def test_4471_camcraft_sim_check_judges_a_posted_program(self):
        text = section("automate/cli.md", "Judge a posted program without a window")
        self.facts(text, "camcraft-sim check", "--stock <box>", "--tools <T map>",
                   "`--dialect`", "`--machine`", "`--wcs G54=x,y,z`",
                   "`--fixture <box>`", "`--start x,y,z`",
                   "`--passive-m 10,11`", "six checks",
                   "names its NC line", "camcraft-sim cl <file.cl>",
                   "this needs `--start`", "a check failed",
                   "were not judged")


if __name__ == "__main__":
    unittest.main()
