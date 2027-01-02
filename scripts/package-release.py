"""Validate a staged PandaMart release and write its exact ZIP contents."""

import argparse
import json
from pathlib import Path
import re
import zipfile


ROOT = Path(__file__).resolve().parent.parent
REQUIRED = {
    "vmod.json",
    "plugins/phonemod.asi",
    "plugins/pandamart.ini",
    "plugins/phonemod.ini",
    "plugins/catalog/catalog.pak",
    "scripts/pandamart_phone_bridge.luau",
}


def version(repo):
    cargo = (repo / "Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'(?m)^version\s*=\s*"([^"]+)"', cargo)
    if not match:
        raise ValueError("Cargo workspace version was not found")
    value = match.group(1)
    manifest = json.loads((repo / "vmod.json").read_text(encoding="utf-8"))
    if manifest.get("version") != value:
        raise ValueError("vmod.json and Cargo.toml versions differ")
    return value


def release_notes(changelog, value):
    text = changelog.read_text(encoding="utf-8")
    heading = re.search(rf"(?m)^## {re.escape(value)}(?:\s.*)?$", text)
    if not heading:
        raise ValueError(f"CHANGELOG.md has no {value} section")
    body = text[heading.end():]
    body = re.split(r"(?m)^#{2,3} ", body, maxsplit=1)[0].strip()
    if not body:
        raise ValueError(f"CHANGELOG.md has no notes for {value}")
    return body + "\n"


def package(release, output, value):
    release = release.resolve()
    output = output.resolve()
    if not release.is_dir():
        raise ValueError(f"release directory not found: {release}")
    if output == release or release in output.parents:
        raise ValueError("ZIP output must be outside the release directory")
    manifest = json.loads((release / "vmod.json").read_text(encoding="utf-8"))
    if manifest.get("version") != value:
        raise ValueError(f"staged vmod version is not {value}")
    files = {path.relative_to(release).as_posix(): path for path in release.rglob("*") if path.is_file()}
    missing = REQUIRED - files.keys()
    if missing:
        raise ValueError(f"release is missing required files: {', '.join(sorted(missing))}")
    catalog = {name for name in files if name.startswith("plugins/catalog/")}
    if catalog != {"plugins/catalog/catalog.pak"}:
        raise ValueError(f"release catalog must contain only catalog.pak: {', '.join(sorted(catalog))}")
    output.parent.mkdir(parents=True, exist_ok=True)
    temporary = output.with_suffix(output.suffix + ".tmp")
    with zipfile.ZipFile(temporary, "w") as archive:
        for name, path in sorted(files.items()):
            info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_STORED if path.suffix.lower() in {".pak", ".png", ".jpg", ".zip"} else zipfile.ZIP_DEFLATED
            info.external_attr = 0o100644 << 16
            archive.writestr(info, path.read_bytes())
    with zipfile.ZipFile(temporary) as archive:
        if set(archive.namelist()) != files.keys() or archive.testzip() is not None:
            raise ValueError("ZIP contents do not match the staged release")
    temporary.replace(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--repo", type=Path, default=ROOT)
    parser.add_argument("--notes-output", type=Path)
    args = parser.parse_args()
    if not re.fullmatch(r"\d+\.\d+\.\d+", args.version):
        raise ValueError("version must be MAJOR.MINOR.PATCH")
    if version(args.repo) != args.version:
        raise ValueError("requested version does not match Cargo.toml and vmod.json")
    package(args.release, args.output, args.version)
    if args.notes_output:
        args.notes_output.parent.mkdir(parents=True, exist_ok=True)
        args.notes_output.write_text(release_notes(args.repo / "CHANGELOG.md", args.version), encoding="utf-8")


if __name__ == "__main__":
    main()
