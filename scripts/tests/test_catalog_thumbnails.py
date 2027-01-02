import importlib.util
import struct
import tempfile
import unittest
import zlib
from pathlib import Path


SCRIPT = Path(__file__).resolve().parents[1] / "validate-catalog-thumbnails.py"
SPEC = importlib.util.spec_from_file_location("catalog_thumbnails", SCRIPT)
tool = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(tool)


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xffffffff)


def png(width, height, pixels, color=6, filter_type=0):
    channels = 2 if color == 4 else 4
    header = struct.pack(">IIBBBBB", width, height, 8, color, 0, 0, 0)
    rows = bytearray()
    previous = bytes(width * channels)
    for y in range(height):
        row = bytes(value for pixel in pixels[y * width:(y + 1) * width] for value in pixel)
        filtered = bytearray()
        for x, value in enumerate(row):
            a = row[x - channels] if x >= channels else 0
            b = previous[x]
            c = previous[x - channels] if x >= channels else 0
            add = (0, a, b, (a + b) // 2, tool.paeth(a, b, c))[filter_type]
            filtered.append((value - add) & 255)
        rows.append(filter_type)
        rows.extend(filtered)
        previous = row
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


class CatalogThumbnailsTests(unittest.TestCase):
    def test_catalog_ids_follow_saved_keys_and_include_cruise_ship(self):
        ids = tool.catalog_ids()
        self.assertEqual(ids["vehicles"]["aa1fd368"], "submersible")
        self.assertEqual(ids["vehicles"]["43525553"], "Cruise ship")
        self.assertIn("0", ids["furniture"])
        self.assertIn("400", ids["furniture"])
        self.assertIn("5054ff00", ids["pets"])
        self.assertIn("5054ff34", ids["pets"])

    def test_rgba_and_grayscale_alpha_accept_every_png_filter(self):
        for filter_type in range(5):
            for color, pixels in ((6, [(10, 20, 30, 0), (40, 50, 60, 128), (70, 80, 90, 255)]),
                                  (4, [(20, 0), (40, 128), (60, 255)])):
                with self.subTest(filter=filter_type, color=color):
                    self.assertEqual(tool.png_alpha(png(3, 1, pixels, color, filter_type), 512), (3, 1, 0, 255))

    def test_opaque_fully_transparent_bad_size_and_corrupt_pngs_fail(self):
        for pixels in ([(10, 20, 30, 255)], [(10, 20, 30, 0)]):
            with self.assertRaisesRegex(ValueError, "transparent and visible"):
                tool.png_alpha(png(1, 1, pixels), 512)
        valid = png(1, 1, [(10, 20, 30, 0)])
        with self.assertRaisesRegex(ValueError, "exceeds"):
            tool.png_alpha(valid, 0)
        bad = bytearray(valid)
        bad[-1] ^= 1
        with self.assertRaisesRegex(ValueError, "checksum"):
            tool.png_alpha(bad, 512)

    def test_validation_rejects_unknown_or_bad_files_and_allows_explicit_exceptions(self):
        ids = {"vehicles": {"00000001": "one", "00000002": "two"}, "furniture": {"0": "zero"}, "pets": {}}
        with tempfile.TemporaryDirectory() as tmp:
            catalog = Path(tmp)
            folder = catalog / "thumbnails" / "vehicles"
            folder.mkdir(parents=True)
            (folder / "00000001.png").write_bytes(png(2, 1, [(10, 20, 30, 0), (40, 50, 60, 255)]))
            (folder / "deadbeef.png").write_bytes(b"bad")
            (folder / "wrong.png").write_bytes(b"bad")
            errors, missing, counts = tool.validate(catalog, ids, ("vehicles", "furniture"), {}, 512)
            self.assertEqual(counts["vehicles"], (1, 2))
            self.assertEqual(missing["vehicles"], ["00000002"])
            self.assertEqual(missing["furniture"], ["0"])
            self.assertTrue(any("unknown catalog ID" in error for error in errors))
            self.assertTrue(any("invalid thumbnail filename" in error for error in errors))
            _, missing, _ = tool.validate(catalog, ids, ("vehicles",), {"vehicles": {"00000002"}}, 512)
            self.assertEqual(missing["vehicles"], [])


if __name__ == "__main__":
    unittest.main()
