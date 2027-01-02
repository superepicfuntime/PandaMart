import importlib.util
import tempfile
import unittest
from pathlib import Path


SCRIPT = Path(__file__).resolve().parents[1] / "studio-thumbnails.py"
SPEC = importlib.util.spec_from_file_location("studio_thumbnails", SCRIPT)
tool = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(tool)


def capture(width=64, height=64, subject=False):
    pixels = bytearray()
    for y in range(height):
        for x in range(width):
            inside = subject and 18 <= x < 46 and 20 <= y < 44
            pixels.extend((240, 30, 40, 255) if inside else (15, 20, 25, 255))
    return tool.write_png(width, height, pixels)


class StudioThumbnailsTests(unittest.TestCase):
    def test_paired_captures_isolate_subject_and_keep_transparent_padding(self):
        output, (width, height, mask) = tool.make_thumbnail(capture(subject=True), capture(), 64)
        w, h, color, rgba = tool.read_png(output)
        self.assertEqual((w, h, color), (64, 64, 6))
        self.assertEqual((width, height), (64, 64))
        self.assertEqual(rgba[3], 0)
        self.assertEqual(rgba[(32 * 64 + 32) * 4 + 3], 255)
        self.assertGreater(mask[30 * 64 + 30], 0)
        self.assertEqual(mask[0], 0)

    def test_empty_pair_and_edge_clipping_are_rejected(self):
        with self.assertRaisesRegex(ValueError, "no sufficiently large subject"):
            tool.make_thumbnail(capture(), capture(), 64)
        with self.assertRaisesRegex(ValueError, "different dimensions"):
            tool.make_thumbnail(capture(64, 64, True), capture(32, 32), 64)
        pixels = bytearray([20, 20, 20, 255] * (64 * 64))
        for y in range(64):
            for x in range(25):
                pixels[(y * 64 + x) * 4:(y * 64 + x) * 4 + 4] = bytes((255, 0, 0, 255))
        with self.assertRaisesRegex(ValueError, "capture edge"):
            tool.make_thumbnail(tool.write_png(64, 64, pixels), capture(), 64)

    def test_region_excludes_world_changes_and_rejects_clipped_subject(self):
        empty = bytearray([20, 20, 20, 255] * (64 * 64))
        subject = bytearray(empty)
        for y in range(64):
            for x in range(64):
                if y < 6 or 18 <= x < 46 and 20 <= y < 44:
                    at = (y * 64 + x) * 4
                    subject[at:at + 4] = bytes((240, 30, 40, 255))
        _, (_, _, mask) = tool.make_thumbnail(tool.write_png(64, 64, subject), tool.write_png(64, 64, empty), 64, roi=(0.1, 0.15, 0.9, 0.9))
        self.assertEqual(mask[2 * 64 + 30], 0)
        self.assertEqual(mask[30 * 64 + 30], 1)
        with self.assertRaisesRegex(ValueError, "region edge"):
            tool.make_thumbnail(tool.write_png(64, 64, subject), tool.write_png(64, 64, empty), 64, roi=(0.1, 0.4, 0.9, 0.9))

    def test_shadow_filter_preserves_dark_vehicle_and_fills_enclosed_holes(self):
        empty = bytearray([180, 160, 140, 255] * (64 * 64))
        subject = bytearray(empty)
        for y in range(15, 45):
            for x in range(15, 45):
                at = (y * 64 + x) * 4
                subject[at:at + 4] = bytes((120, 107, 94, 255) if x < 20 else (20, 18, 16, 255))
        for y in range(45, 50):
            for x in range(20, 45):
                at = (y * 64 + x) * 4
                subject[at:at + 4] = bytes((70, 63, 56, 255))
                empty[at:at + 4] = bytes((35, 32, 28, 255))
        for y in range(25, 35):
            for x in range(25, 35):
                at = (y * 64 + x) * 4
                subject[at:at + 4] = empty[at:at + 4]
        _, (_, _, mask) = tool.make_thumbnail(tool.write_png(64, 64, subject), tool.write_png(64, 64, empty), 64, shadow=True, fill=100)
        self.assertEqual(mask[30 * 64 + 17], 0)
        self.assertEqual(mask[30 * 64 + 22], 1)
        self.assertEqual(mask[30 * 64 + 30], 1)
        self.assertEqual(mask[47 * 64 + 30], 0)

    def test_green_screen_keeps_dark_and_green_vehicle_paint(self):
        empty = bytearray([5, 190, 8, 255] * (64 * 64))
        subject = bytearray(empty)
        for y in range(18, 46):
            for x in range(18, 46):
                at = (y * 64 + x) * 4
                subject[at:at + 4] = bytes((10, 14, 12, 255) if x < 30 else (25, 75, 20, 255))
        for y in range(10, 18):
            at = (y * 64 + 25) * 4
            subject[at:at + 4] = bytes((10, 14, 12, 255))
        _, (_, _, mask) = tool.make_thumbnail(tool.write_png(64, 64, subject), tool.write_png(64, 64, empty), 64, green=True)
        self.assertEqual(mask[30 * 64 + 22], 1)
        self.assertEqual(mask[30 * 64 + 35], 1)
        self.assertEqual(mask[12 * 64 + 25], 1)
        self.assertEqual(mask[10 * 64 + 10], 0)

    def test_black_backdrop_grows_connected_weak_details_but_not_noise(self):
        empty = bytearray([5, 5, 5, 255] * (64 * 64))
        subject = bytearray(empty)
        for y in range(18, 46):
            for x in range(18, 46):
                at = (y * 64 + x) * 4
                subject[at:at + 4] = bytes((180, 180, 180, 255))
        for y in range(15, 18):
            at = (y * 64 + 30) * 4
            subject[at:at + 4] = bytes((17, 17, 17, 255))
        subject[(4 * 64 + 4) * 4:(4 * 64 + 4) * 4 + 4] = bytes((17, 17, 17, 255))
        _, (_, _, mask) = tool.make_thumbnail(tool.write_png(64, 64, subject), tool.write_png(64, 64, empty), 64, grow=3)
        self.assertEqual(mask[15 * 64 + 30], 1)
        self.assertEqual(mask[4 * 64 + 4], 0)

    def test_cli_requires_both_captures_and_does_not_overwrite(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            captures = root / "capture"
            output = root / "output"
            captures.mkdir()
            (captures / "studio-51957fdf-vehicle.png").write_bytes(capture(subject=True))
            self.assertEqual(tool.main(["--capture", str(captures), "--output", str(output), "--key", "51957fdf"]), 1)
            (captures / "studio-51957fdf-empty.png").write_bytes(capture())
            self.assertEqual(tool.main(["--capture", str(captures), "--output", str(output), "--key", "51957fdf"]), 0)
            self.assertTrue((output / "51957fdf.png").is_file())
            self.assertEqual(tool.main(["--capture", str(captures), "--output", str(output), "--key", "51957fdf"]), 1)


if __name__ == "__main__":
    unittest.main()
