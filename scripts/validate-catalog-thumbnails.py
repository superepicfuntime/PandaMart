"""Validate prepared catalog thumbnails without external Python packages."""

import argparse
import csv
import re
import sys
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from catalog_png import paeth, read_png
CATEGORIES = ("vehicles", "furniture", "pets")


def constant(path, name):
    match = re.search(rf"\bconst {name}: u32 = (0x[0-9a-fA-F_]+);", path.read_text(encoding="utf-8"))
    if not match:
        raise ValueError(f"Cannot find {name} in {path}")
    return int(match.group(1), 16)


def catalog_ids(root=ROOT):
    source = root / "src" / "gameplay"
    vehicles = {}
    for line in (source / "vehicles.tsv").read_text(encoding="utf-8").splitlines():
        key, model = line.split("\t")
        key = f"{int(key, 16):08x}"
        if key in vehicles:
            raise ValueError(f"Duplicate vehicle ID: {key}")
        vehicles[key] = model
    cruise = f"{constant(source / 'shopcruise.rs', 'KEY'):08x}"
    if cruise in vehicles:
        raise ValueError(f"Duplicate cruise ID: {cruise}")
    vehicles[cruise] = "Cruise ship"
    with (root / "furniture-catalog-multi.csv").open(encoding="utf-8-sig", newline="") as handle:
        furniture = {row["kind_id"]: row["name"] for row in csv.DictReader(handle)}
    if set(furniture) != {str(i) for i in range(len(furniture))}:
        raise ValueError("Furniture kind IDs are not contiguous in saved order")
    species = (source / "shoppetlist.rs").read_text(encoding="utf-8")
    count = re.search(r"const SPECIES: \[Species; (\d+)\]", species)
    if not count:
        raise ValueError("Cannot find the pet species count")
    pet_base = constant(source / "shoppets.rs", "BASE") | 0xff00
    pets = {f"{pet_base | i:08x}": f"species {i}" for i in range(int(count.group(1)))}
    return {"vehicles": vehicles, "furniture": furniture, "pets": pets}


def png_alpha(data, max_size):
    width, height, color, rgba = read_png(data, max_size)
    if color not in (4, 6):
        raise ValueError("expected noninterlaced 8-bit grayscale-alpha or RGBA PNG")
    minimum, maximum = min(rgba[3::4]), max(rgba[3::4])
    if minimum != 0 or maximum == 0:
        raise ValueError("thumbnail must contain transparent and visible pixels")
    return width, height, minimum, maximum


def valid_id(category, name):
    if category == "furniture":
        return re.fullmatch(r"(0|[1-9]\d*)\.png", name) is not None
    return re.fullmatch(r"[0-9a-f]{8}\.png", name) is not None


def validate(catalog, ids, categories, allowed_missing, max_size):
    errors, missing, counts = [], {}, {}
    for category in categories:
        folder = catalog / "thumbnails" / category
        found = set()
        if folder.exists() and not folder.is_dir():
            errors.append(f"{category}: thumbnail path is not a directory")
        if folder.is_dir():
            for path in sorted(folder.rglob("*.png")):
                if path.parent != folder or not valid_id(category, path.name):
                    errors.append(f"{category}/{path.relative_to(folder)}: invalid thumbnail filename or layout")
                    continue
                key = path.stem
                if key not in ids[category]:
                    errors.append(f"{category}/{path.name}: unknown catalog ID")
                    continue
                found.add(key)
                try:
                    png_alpha(path.read_bytes(), max_size)
                except (OSError, ValueError) as why:
                    errors.append(f"{category}/{path.name}: {why}")
        missing[category] = sorted(set(ids[category]) - found - allowed_missing.get(category, set()), key=lambda x: int(x, 16) if category != "furniture" else int(x))
        counts[category] = (len(found), len(ids[category]))
    return errors, missing, counts


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalog", type=Path, default=ROOT / "release" / "plugins" / "catalog")
    parser.add_argument("--category", action="append", choices=CATEGORIES)
    parser.add_argument("--require-all", action="store_true", help="Fail for missing catalog IDs")
    parser.add_argument("--allow-missing", action="append", default=[], metavar="CATEGORY:ID")
    parser.add_argument("--list-missing", action="store_true")
    parser.add_argument("--max-size", type=int, default=512)
    args = parser.parse_args(argv)
    if args.max_size < 1 or args.max_size > 8192:
        parser.error("--max-size must be 1..8192")
    ids = catalog_ids()
    allowed = {}
    for item in args.allow_missing:
        category, separator, key = item.partition(":")
        if not separator or category not in ids or key not in ids[category]:
            parser.error(f"unknown catalog ID: {item}")
        allowed.setdefault(category, set()).add(key)
    categories = args.category or CATEGORIES
    errors, missing, counts = validate(args.catalog, ids, categories, allowed, args.max_size)
    for category, (found, total) in counts.items():
        print(f"{category}: {found}/{total} thumbnails; {len(missing[category])} missing")
        if args.list_missing:
            for key in missing[category]:
                print(f"  {key}: {ids[category][key]}")
    for error in errors:
        print(error)
    return int(bool(errors) or (args.require_all and any(missing.values())))


if __name__ == "__main__":
    raise SystemExit(main())
