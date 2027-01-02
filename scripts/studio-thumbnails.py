"""Make transparent vehicle thumbnails from paired PandaMart studio captures."""

import argparse
import re
import sys
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from catalog_png import read_png, write_png


def green_pixel(pixel):
    r, g, b = pixel
    return g > r + 25 and g > b + 25 and g >= 45


def mask_of(subject, empty, width, height, threshold, roi=None, shadow=False, fill=8192, green=False, grow=2):
    if len(subject) != width * height * 4 or len(empty) != len(subject):
        raise ValueError("studio captures have different pixel buffers")
    if roi is None:
        roi = (0, 0, width, height)
    raw = bytearray(width * height)
    weak = bytearray(width * height)
    for y in range(roi[1], roi[3]):
        for x in range(roi[0], roi[2]):
            i = y * width + x
            at = i * 4
            foreground = subject[at:at + 3]
            background = empty[at:at + 3]
            difference = max(abs(foreground[c] - background[c]) for c in range(3))
            if green and green_pixel(background):
                if green_pixel(foreground) and difference <= threshold:
                    continue
                raw[i] = 1
                continue
            if difference > max(3, threshold // 2):
                weak[i] = 1
            if difference <= threshold:
                continue
            if shadow and min(background) > 20:
                ratios = [foreground[c] / background[c] for c in range(3)]
                spread = max(ratios) - min(ratios)
                if spread <= 0.12:
                    darkened = min(background) > 64 and min(ratios) >= 0.45 and max(ratios) <= 0.95
                    lit = max(background) < 160 and max(foreground) < 160 and difference <= 60 and min(ratios) >= 1.05 and max(ratios) <= 2.5
                    if darkened or lit:
                        weak[i] = 0
                        continue
            raw[i] = 1
    mask = raw if green else bytearray(len(raw))
    if not green:
        for y in range(roi[1], roi[3]):
            for x in range(roi[0], roi[2]):
                count = sum(raw[j * width + i] for j in range(max(0, y - 1), min(height, y + 2))
                            for i in range(max(0, x - 1), min(width, x + 2)))
                mask[y * width + x] = count >= 3
    seen = bytearray(len(mask))
    best = []
    for start, active in enumerate(mask):
        if not active or seen[start]:
            continue
        seen[start] = 1
        todo, component = [start], []
        while todo:
            at = todo.pop()
            component.append(at)
            x, y = at % width, at // width
            for j in range(max(0, y - 1), min(height, y + 2)):
                for i in range(max(0, x - 1), min(width, x + 2)):
                    n = j * width + i
                    if mask[n] and not seen[n]:
                        seen[n] = 1
                        todo.append(n)
        if len(component) > len(best):
            best = component
    if len(best) < max(16, width * height // 10000):
        raise ValueError("no sufficiently large subject found in the capture pair")
    mask = bytearray(len(mask))
    for at in best:
        mask[at] = 1
    if not green and grow:
        todo = list(best)
        reached = bytearray(len(mask))
        for at in best:
            reached[at] = 1
        for _ in range(grow):
            following = []
            for at in todo:
                x, y = at % width, at // width
                for j in range(max(0, y - 1), min(height, y + 2)):
                    for i in range(max(0, x - 1), min(width, x + 2)):
                        n = j * width + i
                        if not reached[n] and weak[n]:
                            reached[n] = 1
                            mask[n] = 1
                            following.append(n)
            todo = following
    outside = bytearray(len(mask))
    todo = []
    for x in range(width):
        todo.extend((x, (height - 1) * width + x))
    for y in range(height):
        todo.extend((y * width, y * width + width - 1))
    while todo:
        at = todo.pop()
        if outside[at] or mask[at]:
            continue
        outside[at] = 1
        x, y = at % width, at // width
        if x: todo.append(at - 1)
        if x + 1 < width: todo.append(at + 1)
        if y: todo.append(at - width)
        if y + 1 < height: todo.append(at + width)
    for start, marked in enumerate(outside):
        if marked or mask[start]:
            continue
        todo, hole = [start], []
        outside[start] = 1
        while todo:
            at = todo.pop()
            hole.append(at)
            x, y = at % width, at // width
            for n in (at - 1 if x else -1, at + 1 if x + 1 < width else -1,
                      at - width if y else -1, at + width if y + 1 < height else -1):
                if n >= 0 and not outside[n] and not mask[n]:
                    outside[n] = 1
                    todo.append(n)
        if len(hole) <= fill:
            for at in hole:
                mask[at] = 1
    xs = [i % width for i in best]
    ys = [i // width for i in best]
    return mask, (min(xs), min(ys), max(xs) + 1, max(ys) + 1)


def sample(pixels, width, height, x, y):
    x0, y0 = int(x), int(y)
    if x < 0 or y < 0 or x0 >= width or y0 >= height:
        return (0, 0, 0, 0)
    x1, y1 = min(x0 + 1, width - 1), min(y0 + 1, height - 1)
    fx, fy = x - x0, y - y0
    result = [0.0] * 4
    for px, py, weight in ((x0, y0, (1 - fx) * (1 - fy)), (x1, y0, fx * (1 - fy)),
                           (x0, y1, (1 - fx) * fy), (x1, y1, fx * fy)):
        at = (py * width + px) * 4
        a = pixels[at + 3] * weight
        for c in range(3):
            result[c] += pixels[at + c] * a
        result[3] += a
    if result[3] == 0:
        return (0, 0, 0, 0)
    return tuple(round(result[c] / result[3]) for c in range(3)) + (round(result[3]),)


def make_thumbnail(subject, empty, size=512, threshold=18, padding=0.08, roi=None, shadow=False, fill=8192, green=False, grow=2):
    sw, sh, _, subject = read_png(subject)
    ew, eh, _, empty = read_png(empty)
    if (sw, sh) != (ew, eh):
        raise ValueError("studio captures have different dimensions")
    if roi is not None:
        if len(roi) != 4 or not 0 <= roi[0] < roi[2] <= 1 or not 0 <= roi[1] < roi[3] <= 1:
            raise ValueError("ROI must be left,top,right,bottom fractions from 0 to 1")
        roi = tuple(round(value * (sw if index % 2 == 0 else sh)) for index, value in enumerate(roi))
    mask, (x0, y0, x1, y1) = mask_of(subject, empty, sw, sh, threshold, roi, shadow, fill, green, grow)
    active = [i for i, value in enumerate(mask) if value]
    if active:
        x0 = min(i % sw for i in active); x1 = max(i % sw for i in active) + 1
        y0 = min(i // sw for i in active); y1 = max(i // sw for i in active) + 1
    if x0 <= 0 or y0 <= 0 or x1 >= sw or y1 >= sh:
        raise ValueError("subject reaches the capture edge; move the camera back")
    if roi is not None and (x0 <= roi[0] or y0 <= roi[1] or x1 >= roi[2] or y1 >= roi[3]):
        raise ValueError("subject reaches the capture region edge; widen --roi")
    rgba = bytearray(len(subject))
    for at, active in enumerate(mask):
        if not active:
            continue
        x, y = at % sw, at // sw
        edge = any(not mask[j * sw + i] for j in range(max(0, y - 1), min(sh, y + 2))
                   for i in range(max(0, x - 1), min(sw, x + 2)))
        rgba[at * 4:at * 4 + 4] = subject[at * 4:at * 4 + 3] + bytes((192 if edge else 255,))
    side = max(x1 - x0, y1 - y0) * (1 + 2 * padding)
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    output = bytearray(size * size * 4)
    for y in range(size):
        for x in range(size):
            sx = cx + (x + 0.5 - size / 2) * side / size - 0.5
            sy = cy + (y + 0.5 - size / 2) * side / size - 0.5
            at = (y * size + x) * 4
            output[at:at + 4] = bytes(sample(rgba, sw, sh, sx, sy))
    return write_png(size, size, output), (sw, sh, mask)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--capture", type=Path, required=True)
    parser.add_argument("--output", type=Path, default=ROOT / "target" / "studio-thumbnails")
    parser.add_argument("--key", action="append", help="Eight-digit catalog ID; repeat to select models")
    parser.add_argument("--size", type=int, default=512)
    parser.add_argument("--threshold", type=int, default=18)
    parser.add_argument("--padding", type=float, default=0.08)
    parser.add_argument("--roi", help="Optional left,top,right,bottom fractions, e.g. 0.1,0.12,0.9,0.9")
    parser.add_argument("--shadow", action="store_true", help="Remove connected lighting and shadows that scale the empty backdrop proportionally")
    parser.add_argument("--green", action="store_true", help="Use paired green-screen pixels, preserving green paint that differs from the backdrop")
    parser.add_argument("--fill", type=int, default=8192, help="Maximum enclosed hole in pixels to fill")
    parser.add_argument("--grow", type=int, default=2, help="Expand strong subject edges into connected weak detail pixels")
    parser.add_argument("--mask", action="store_true", help="Also write a diagnostic mask beside each thumbnail")
    parser.add_argument("--overwrite", action="store_true")
    args = parser.parse_args(argv)
    if not 1 <= args.size <= 512 or not 0 <= args.threshold <= 255 or not 0 <= args.padding <= 0.5 or not 0 <= args.fill <= 65536 or not 0 <= args.grow <= 8:
        parser.error("size must be 1..512, threshold 0..255, padding 0..0.5, fill 0..65536, and grow 0..8")
    roi = None
    if args.roi:
        try:
            roi = tuple(float(value) for value in args.roi.split(","))
        except ValueError:
            parser.error("ROI must be four comma-separated fractions")
        if len(roi) != 4 or not 0 <= roi[0] < roi[2] <= 1 or not 0 <= roi[1] < roi[3] <= 1:
            parser.error("ROI must be left,top,right,bottom fractions from 0 to 1")
    if args.key and any(not re.fullmatch(r"[0-9a-f]{8}", key) for key in args.key):
        parser.error("keys must be eight lowercase hex digits")
    keys = set(args.key or [])
    if not keys:
        keys = {m.group(1) for p in args.capture.glob("studio-*-vehicle.png")
                if (m := re.fullmatch(r"studio-([0-9a-f]{8})-vehicle\.png", p.name))}
    if not keys:
        parser.error("no studio capture pairs selected")
    args.output.mkdir(parents=True, exist_ok=True)
    errors = []
    for key in sorted(keys):
        try:
            subject = args.capture / f"studio-{key}-vehicle.png"
            empty = args.capture / f"studio-{key}-empty.png"
            output = args.output / f"{key}.png"
            if output.exists() and not args.overwrite:
                raise ValueError(f"{output} exists; use --overwrite")
            data, (width, height, mask) = make_thumbnail(subject.read_bytes(), empty.read_bytes(), args.size, args.threshold, args.padding, roi, args.shadow, args.fill, args.green, args.grow)
            output.write_bytes(data)
            if args.mask:
                masks = args.output.parent / "masks"
                masks.mkdir(parents=True, exist_ok=True)
                rgba = bytearray()
                for at, value in enumerate(mask):
                    rgba.extend((255, 255, 255, 255) if value else (0, 0, 0, 255))
                (masks / f"{key}.png").write_bytes(write_png(width, height, rgba))
            print(f"{key}: {output}")
        except (OSError, ValueError) as why:
            errors.append(f"{key}: {why}")
    for error in errors:
        print(error, file=sys.stderr)
    return int(bool(errors))


if __name__ == "__main__":
    raise SystemExit(main())
