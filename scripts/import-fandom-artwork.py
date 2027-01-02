"""Import licensed GTA VI screenshot defaults from the GTA Wiki gallery."""

import argparse
import csv
import html
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import sys
import time
from urllib.parse import quote, urlencode
from urllib.request import Request, urlopen


ROOT = Path(__file__).resolve().parent.parent
VERSION = json.loads((ROOT / "vmod.json").read_text(encoding="utf-8"))["version"]
API = "https://gta.fandom.com/api.php?"
WIKI = "https://gta.fandom.com/wiki/"
POLICY = WIKI + "GTA_Wiki:Copyright"
ALIASES = {
    "airbus": "Airport_Bus", "asterope2": "Asterope_GZ", "baller2": "Baller",
    "baller8": "Baller_ST-D", "blazer4": "Street_Blazer", "coach": "Dashound",
    "carbonrs": "Carbon_RS", "cavalcade3": "Cavalcade_XL", "cheetah2": "Cheetah_Classic",
    "comet7": "Comet_S2_Cabrio", "coquette2": "Coquette_Classic", "coquette4": "Coquette_D10",
    "dominator7": "Dominator_ASP", "dominator9": "Dominator_GT", "double": "Double_T",
    "drafter": "8F_Drafter", "elegy": "Elegy_Retro_Custom", "fcr": "FCR_1000",
    "firetruk": "Pumper", "gauntlet4": "Gauntlet_Hellfire", "gauntlet5": "Gauntlet_Classic_Custom",
    "impaler5": "Impaler_SZ", "impaler6": "Impaler_LX", "infernus2": "Infernus_Classic",
    "italirsx": "Itali_RSX", "landstalker2": "Landstalker_XL", "lazer": "P-996_LAZER",
    "riot": "Police_Riot", "schafter3": "Schafter_V12", "seasparrow": "Sea_Sparrow",
    "tailgater2": "Tailgater_S", "towtruck": "Tow_Truck", "tulip2": "Tulip_M-100",
    "vigero3": "Vigero_ZX_Convertible", "vstr": "V-STR", "windsor2": "Windsor_Drop",
    "youga2": "Youga_Classic",
}


def normalize(value):
    return re.sub(r"[^a-z0-9]", "", html.unescape(value).lower())


class Gallery(HTMLParser):
    def __init__(self):
        super().__init__()
        self.current = None
        self.images = {}

    def handle_starttag(self, tag, attributes):
        attrs = dict(attributes)
        if tag == "div" and "gallery-image-wrapper" in attrs.get("class", ""):
            self.current = attrs.get("id")
        if tag == "img" and self.current and attrs.get("data-image-name"):
            name = html.unescape(attrs["data-image-name"])
            if name.lower() != "vehicleplaceholder.png":
                self.images.setdefault(self.current, name)

    def handle_endtag(self, tag):
        if tag == "div" and self.current:
            self.current = None


def get(url):
    request = Request(url, headers={"User-Agent": f"Mozilla/5.0 PandaMart/{VERSION}"})
    with urlopen(request, timeout=20) as response:
        return response.read()


def api(**parameters):
    return json.loads(get(API + urlencode(parameters, quote_via=quote)))


def gallery(html_text):
    parser = Gallery()
    parser.feed(html_text)
    return parser.images


def matching(models, images):
    by_normal = {}
    for page in images:
        by_normal.setdefault(normalize(page), []).append(page)
    for key, model in models:
        page = ALIASES.get(model)
        if page is None:
            exact = by_normal.get(normalize(model), [])
            if len(exact) == 1:
                page = exact[0]
        if page in images:
            yield key, model, page, images[page]


def screenshot_license(text):
    if not re.search(r"==\s*Licensing\s*==", text, re.I):
        return False
    return bool(re.search(r"\{\{\s*(?:gtavi\s+screenshot|screenshot\s*\|\s*Grand Theft Auto VI)\b", text, re.I))


def file_info(names):
    result = {}
    for start in range(0, len(names), 25):
        titles = "|".join("File:" + name for name in names[start:start + 25])
        data = api(action="query", titles=titles, prop="imageinfo|revisions",
                   iiprop="url|user|comment", rvprop="content", rvslots="main", format="json")
        for page in data.get("query", {}).get("pages", {}).values():
            title = page.get("title", "").removeprefix("File:")
            revisions = page.get("revisions", [])
            slots = revisions[0].get("slots", {}).get("main", {}) if revisions else {}
            content = slots.get("*", "")
            info = page.get("imageinfo", [])
            if info and screenshot_license(content):
                result[title] = info[0]
    return result


def models(path):
    return [(key, model.strip()) for line in path.read_text(encoding="utf-8").splitlines()
            if (parts := line.split("\t")) and len(parts) == 2
            for key, model in [(parts[0], parts[1])]]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=ROOT / "assets")
    parser.add_argument("--manifest", type=Path, default=ROOT / "src" / "gameplay" / "fandom-artwork.tsv")
    parser.add_argument("--keys", help="Optional comma-separated catalog IDs for a targeted import")
    args = parser.parse_args()
    selected = {key.strip().lower().removeprefix("0x") for key in args.keys.split(",")} if args.keys else None
    page = api(action="parse", page="Vehicles_in_GTA_VI", prop="text", format="json")
    images = gallery(page["parse"]["text"]["*"])
    rows = [(key, model, page, name) for key, model, page, name in matching(models(ROOT / "src" / "gameplay" / "vehicles.tsv"), images)
            if key.lower().removeprefix("0x") in selected] if selected else list(matching(models(ROOT / "src" / "gameplay" / "vehicles.tsv"), images))
    info = file_info(list(dict.fromkeys(name for _, _, _, name in rows)))
    output = args.output / "vehicles"
    output.mkdir(parents=True, exist_ok=True)
    manifest = []
    for key, model, page, name in rows:
        item = info.get(name)
        if not item:
            print(f"skip {model}: no GTA VI screenshot license on {name}", file=sys.stderr)
            continue
        target = output / f"{int(key, 16):08x}.png"
        if not target.is_file():
            url = item["url"]
            url += ("&" if "?" in url else "?") + "format=original"
            data = get(url)
            if not data.startswith(b"\x89PNG\r\n\x1a\n"):
                print(f"skip {model}: source did not return PNG", file=sys.stderr)
                continue
            temporary = target.with_suffix(".tmp")
            temporary.write_bytes(data)
            temporary.replace(target)
            time.sleep(0.15)
        manifest.append((key, model, name, item.get("descriptionurl", WIKI + "File:" + quote(name.replace(" ", "_"))), item.get("user", ""), POLICY))
    if args.keys:
        existing = {}
        if args.manifest.is_file():
            with args.manifest.open(encoding="utf-8", newline="") as stream:
                existing = {row[0]: row for row in csv.reader(stream, delimiter="\t") if row and row[0] != "key"}
        for row in manifest:
            existing[row[0]] = row
        manifest = list(existing.values())
    args.manifest.parent.mkdir(parents=True, exist_ok=True)
    with args.manifest.open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow(("key", "model", "file", "file_page", "uploader", "policy"))
        writer.writerows(manifest)
    (args.output / "fandom-credits.tsv").write_bytes(args.manifest.read_bytes())
    originals = args.output / "originals.tsv"
    if originals.is_file():
        with originals.open(encoding="utf-8", newline="") as stream:
            rows = list(csv.reader(stream, delimiter="\t"))
        updated = [row for row in rows if row[0] == "key" or row[0] not in {item[0] for item in manifest}]
        with originals.open("w", encoding="utf-8", newline="") as stream:
            csv.writer(stream, delimiter="\t", lineterminator="\n").writerows(updated)
    print(f"{len(manifest)} licensed Fandom defaults; {len(rows) - len(manifest)} skipped.")


if __name__ == "__main__":
    main()
