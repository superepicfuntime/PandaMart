"""Merge offline artwork and package the runtime catalog into an indexed PAK."""

import argparse
import csv
import io
from pathlib import Path
import re
import stat
import struct
import zlib


ROOT = Path(__file__).resolve().parent.parent
MAGIC = b"PMCAT001"
HEADER = struct.Struct("<8sQII")
ENTRY = struct.Struct("<H")
META = struct.Struct("<QQI")
REPORTS = {"originals.tsv", "fandom-credits.tsv"}


def safe_name(name):
    name = name.replace("\\", "/")
    if (not name or name.startswith("/") or any(p in ("", ".", "..") for p in name.split("/"))
            or any(ord(c) < 32 for c in name) or len(name.encode("utf-8")) > 65535):
        raise ValueError(f"unsafe catalog entry: {name!r}")
    return name


def index(data):
    if len(data) < HEADER.size:
        raise ValueError("catalog archive header is truncated")
    magic, offset, count, reserved = HEADER.unpack_from(data)
    if magic != MAGIC or reserved != 0 or offset < HEADER.size or offset > len(data) or count > 100000:
        raise ValueError("invalid catalog archive header")
    at = offset
    entries = {}
    for _ in range(count):
        if at + ENTRY.size > len(data):
            raise ValueError("catalog archive index is truncated")
        length = ENTRY.unpack_from(data, at)[0]
        at += ENTRY.size
        if at + length + META.size > len(data):
            raise ValueError("catalog archive entry is truncated")
        name = safe_name(data[at:at + length].decode("utf-8"))
        at += length
        start, size, checksum = META.unpack_from(data, at)
        at += META.size
        if name in entries or start < HEADER.size or start + size > offset:
            raise ValueError(f"invalid catalog archive entry: {name}")
        entries[name] = (start, size, checksum)
    if at != len(data):
        raise ValueError("catalog archive has trailing index data")
    return entries


def entry(data, name):
    return entry_from(data, index(data), name)


def entry_from(data, entries, name):
    start, size, checksum = entries[safe_name(name)]
    content = data[start:start + size]
    if zlib.crc32(content) != checksum:
        raise ValueError(f"catalog archive checksum mismatch: {name}")
    return content


def archive(entries):
    data = bytearray(HEADER.size)
    directory = bytearray()
    for name, content in sorted(entries.items()):
        name = safe_name(name)
        encoded = name.encode("utf-8")
        start = len(data)
        data.extend(content)
        directory.extend(ENTRY.pack(len(encoded)))
        directory.extend(encoded)
        directory.extend(META.pack(start, len(content), zlib.crc32(content)))
    offset = len(data)
    data.extend(directory)
    data[:HEADER.size] = HEADER.pack(MAGIC, offset, len(entries), 0)
    return bytes(data)


def loose(root):
    result = {}
    for path in root.rglob("*"):
        if not path.is_file() or path.is_symlink():
            continue
        name = safe_name(path.relative_to(root).as_posix())
        if name == "catalog.pak" or name.startswith("fandom/"):
            continue
        if path.suffix.lower() == ".png" or name in REPORTS:
            result[name] = path.read_bytes()
    return result


def artwork(root):
    result = {}
    folder = root / "vehicles"
    if not folder.is_dir():
        return result
    for path in folder.glob("*.png"):
        if path.is_symlink() or not re.fullmatch(r"[0-9a-fA-F]{8}", path.stem):
            continue
        result[path.stem.lower()] = path.read_bytes()
    return result


def merge(catalog, artwork_root):
    existing = catalog / "catalog.pak"
    result = {}
    if existing.is_file():
        data = existing.read_bytes()
        entries = index(data)
        for name in entries:
            result[name] = entry_from(data, entries, name)
    result.update(loose(catalog))
    replacements = artwork(catalog / "fandom")
    if artwork_root:
        replacements.update(artwork(artwork_root))
    for key, content in replacements.items():
        result[f"vehicles/{key}.png"] = content
    return result, replacements


def originals(models, entries, replacements):
    rows = []
    for line in models.read_text(encoding="utf-8").splitlines():
        if "\t" not in line:
            continue
        key, model = line.split("\t", 1)
        short = key.removeprefix("0x").lower()
        if short in replacements:
            continue
        name = f"vehicles/{short}.png"
        rows.append((key, model.strip(), "original" if name in entries else "missing", name))
    return rows


def report_rows(data):
    return list(csv.reader(io.StringIO(data.decode("utf-8")), delimiter="\t"))[1:]


def write_report(path, rows):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow(("key", "model", "status", "file"))
        writer.writerows(rows)


def prune(catalog, entries, replacements):
    parents = set()
    def remove(path):
        mode = path.stat()
        if getattr(mode, "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_READONLY", 0):
            path.chmod(mode.st_mode | stat.S_IWRITE)
        path.unlink()
        parents.add(path.parent)
    for path in catalog.rglob("*"):
        if path.is_symlink():
            continue
        name = safe_name(path.relative_to(catalog).as_posix())
        if not path.is_file():
            continue
        if name in REPORTS:
            remove(path)
        elif name in entries and path.read_bytes() == entries[name]:
            remove(path)
        elif name.startswith("vehicles/") and path.stem.lower() in replacements:
            remove(path)
        elif name.startswith("fandom/vehicles/") and path.stem.lower() in replacements:
            if path.read_bytes() == replacements[path.stem.lower()]:
                remove(path)
    credits = catalog / "fandom" / "credits.tsv"
    if credits.is_file():
        remove(credits)
    for parent in sorted(parents, key=lambda p: len(p.parts), reverse=True):
        while parent != catalog and parent.is_dir() and not any(parent.iterdir()):
            parent.rmdir()
            parent = parent.parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalog", type=Path, default=ROOT / "assets")
    parser.add_argument("--artwork", type=Path, help="Optional legacy Fandom folder to merge")
    parser.add_argument("--models", type=Path, default=ROOT / "src" / "gameplay" / "vehicles.tsv")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--originals-manifest", type=Path)
    parser.add_argument("--prune", action="store_true")
    args = parser.parse_args()
    entries, replacements = merge(args.catalog, args.artwork)
    if not entries:
        raise SystemExit("no catalog PNGs were found")
    output = args.output or ROOT / "release" / "plugins" / "catalog" / "catalog.pak"
    output.parent.mkdir(parents=True, exist_ok=True)
    rows = []
    if "originals.tsv" in entries:
        rows = report_rows(entries["originals.tsv"])
        if args.models.is_file():
            unchanged = {row[0].removeprefix("0x").lower() for row in rows}
            for line in args.models.read_text(encoding="utf-8").splitlines():
                if "\t" not in line:
                    continue
                key = line.split("\t", 1)[0].removeprefix("0x").lower()
                name = f"vehicles/{key}.png"
                if key not in unchanged and name in entries:
                    replacements[key] = entries[name]
    if args.artwork and args.models.is_file():
        rows = originals(args.models, entries, replacements)
        report = args.catalog / "originals.tsv"
        if report.is_file():
            report_bytes = report.read_bytes()
        else:
            stream = io.StringIO()
            writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
            writer.writerow(("key", "model", "status", "file"))
            writer.writerows(rows)
            report_bytes = stream.getvalue().encode("utf-8")
        entries["originals.tsv"] = report_bytes
    if args.artwork:
        credits = args.artwork / "credits.tsv"
        if credits.is_file():
            entries["fandom-credits.tsv"] = credits.read_bytes()
    temporary = output.with_suffix(".tmp")
    temporary.write_bytes(archive(entries))
    temporary.replace(output)
    if args.originals_manifest and rows:
        write_report(args.originals_manifest, rows)
    if args.prune:
        prune(output.parent, entries, replacements)
    print(f"Packed {len(entries)} catalog files; {len(replacements)} vehicle replacements; {len(rows)} originals/missing.")


if __name__ == "__main__":
    main()
