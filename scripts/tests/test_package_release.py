import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
import zipfile


SCRIPT = Path(__file__).resolve().parents[1] / "package-release.py"
SPEC = importlib.util.spec_from_file_location("package_release", SCRIPT)
package = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(package)


class PackageReleaseTests(unittest.TestCase):
    def test_zip_matches_release_without_a_wrapping_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            release = root / "release"
            release.mkdir()
            (release / "vmod.json").write_text(json.dumps({"version": "9.0.0"}))
            for name in package.REQUIRED - {"vmod.json"}:
                path = release / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(name.encode())
            output = root / "PandaMart-9.0.0.zip"
            package.package(release, output, "9.0.0")
            with zipfile.ZipFile(output) as archive:
                self.assertEqual(set(archive.namelist()), package.REQUIRED)
                self.assertEqual(archive.read("plugins/catalog/catalog.pak"), b"plugins/catalog/catalog.pak")
            (release / "plugins" / "catalog" / "extra.png").write_bytes(b"extra")
            with self.assertRaisesRegex(ValueError, "only catalog.pak"):
                package.package(release, output, "9.0.0")

    def test_release_notes_stop_at_the_next_section(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "CHANGELOG.md"
            path.write_text("# Changelog\n\n## 9.0.0\n\n- New release.\n\n### Included\n\n- Historical detail.\n\n## 8.1.0\n\n- Old.\n")
            self.assertEqual(package.release_notes(path, "9.0.0"), "- New release.\n")


if __name__ == "__main__":
    unittest.main()
