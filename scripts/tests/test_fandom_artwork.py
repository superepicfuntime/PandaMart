import importlib.util
from pathlib import Path
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / "import-fandom-artwork.py"
SPEC = importlib.util.spec_from_file_location("fandom_artwork", SCRIPT)
artwork = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(artwork)


class FandomArtworkTests(unittest.TestCase):
    def test_gallery_uses_original_file_names_not_thumbnails(self):
        markup = """<div class="gallery-image-wrapper" id="Astron"><a><img data-image-name="Pfister Astron.png" src="thumbnail"></a></div>
        <div class="gallery-image-wrapper" id="Deviant"><a><img data-image-name="VehiclePlaceholder.png"></a></div>"""
        self.assertEqual(artwork.gallery(markup), {"Astron": "Pfister Astron.png"})

    def test_matching_keeps_known_variants_and_skips_ambiguous_models(self):
        images = {"Astron": "Pfister Astron.png", "Tailgater_S": "Obey Tailgater S.png",
                  "Dominator": "Vapid Dominator.png", "Dominator_ASP": "Vapid Dominator ASP.png"}
        rows = list(artwork.matching([("0x1", "astron"), ("0x2", "tailgater2"), ("0x3", "unknown")], images))
        self.assertEqual(rows, [("0x1", "astron", "Astron", "Pfister Astron.png"),
                                ("0x2", "tailgater2", "Tailgater_S", "Obey Tailgater S.png")])
        self.assertEqual(list(artwork.matching([("0x4", "bobcatxl")], {"Bobcat_500": "Declasse Bobcat 500.png"})), [])
        self.assertEqual(list(artwork.matching([("0x5", "zombieb")], {"Zombie_Bobber": "Western Zombie Bobber.png"})), [])

    def test_only_gta_vi_screenshot_templates_are_eligible(self):
        self.assertTrue(artwork.screenshot_license("== Licensing ==\n{{Gtavi screenshot}}"))
        self.assertTrue(artwork.screenshot_license("== Licensing ==\n{{Screenshot|Grand Theft Auto VI}}"))
        self.assertFalse(artwork.screenshot_license("== Licensing ==\n{{Screenshot|Grand Theft Auto V}}"))
        self.assertFalse(artwork.screenshot_license("{{Gtavi screenshot}}"))


if __name__ == "__main__":
    unittest.main()
