import importlib.util
from pathlib import Path
import tempfile
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / "pack-catalog.py"
SPEC = importlib.util.spec_from_file_location("pack_catalog", SCRIPT)
pack = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(pack)


class CatalogArchiveTests(unittest.TestCase):
    def test_archive_round_trip_and_corruption(self):
        data = pack.archive({"vehicles/b.png": b"second", "vehicles/a.png": b"first"})
        self.assertEqual(pack.entry(data, "vehicles/a.png"), b"first")
        self.assertEqual(pack.entry(data, "vehicles/b.png"), b"second")
        changed = bytearray(data)
        changed[pack.HEADER.size] ^= 1
        with self.assertRaisesRegex(ValueError, "checksum"):
            pack.entry(changed, "vehicles/a.png")

    def test_merge_replacements_prune_loose_and_report_originals(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            catalog = root / "catalog"
            artwork = root / "artwork"
            (catalog / "vehicles").mkdir(parents=True)
            (artwork / "vehicles").mkdir(parents=True)
            (catalog / "vehicles" / "11111111.png").write_bytes(b"old")
            (catalog / "vehicles" / "22222222.png").write_bytes(b"original")
            (catalog / "vehicles" / "22222222.png").chmod(0o444)
            (artwork / "vehicles" / "11111111.png").write_bytes(b"replacement")
            (catalog / "user.txt").write_bytes(b"keep")
            models = root / "vehicles.tsv"
            models.write_text("0x11111111\tfirst\n0x22222222\tsecond\n0x33333333\tmissing\n")
            entries, replacements = pack.merge(catalog, artwork)
            self.assertEqual(entries["vehicles/11111111.png"], b"replacement")
            self.assertEqual(entries["vehicles/22222222.png"], b"original")
            self.assertEqual(pack.originals(models, entries, replacements), [
                ("0x22222222", "second", "original", "vehicles/22222222.png"),
                ("0x33333333", "missing", "missing", "vehicles/33333333.png"),
            ])
            (catalog / "catalog.pak").write_bytes(pack.archive(entries))
            pack.prune(catalog, entries, replacements)
            self.assertFalse((catalog / "vehicles" / "11111111.png").exists())
            self.assertFalse((catalog / "vehicles" / "22222222.png").exists())
            self.assertTrue((catalog / "user.txt").exists())
            self.assertEqual(pack.merge(catalog, artwork)[0]["vehicles/22222222.png"], b"original")

    def test_reports_are_catalog_entries_and_not_left_loose(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = root / "source"
            output = root / "output"
            source.mkdir()
            output.mkdir()
            (source / "originals.tsv").write_bytes(b"report")
            (output / "originals.tsv").write_bytes(b"report")
            entries = pack.loose(source)
            self.assertEqual(entries["originals.tsv"], b"report")
            pack.prune(output, entries, {})
            self.assertFalse((output / "originals.tsv").exists())
            self.assertTrue((source / "originals.tsv").exists())


if __name__ == "__main__":
    unittest.main()
