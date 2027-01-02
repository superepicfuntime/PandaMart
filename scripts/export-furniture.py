"""Export the furniture catalog for recategorization, without renumbering saved IDs."""

import argparse
import csv
import re
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "src" / "gameplay"
STRING = r'"([^"]*)"'


def section(text, start, end):
    return text.split(start, 1)[1].split(end, 1)[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", nargs="?", type=Path, default=ROOT / "furniture-catalog.csv")
    output = parser.parse_args().output
    plan = (SOURCE / "shopfurnitureplan.rs").read_text(encoding="utf-8")
    config = (SOURCE / "shopconfig.rs").read_text(encoding="utf-8")
    mapping = (ROOT / "src" / "state" / "settings" / "furniture_catalog.rs").read_text(encoding="utf-8")

    catalog = section(plan, "pub(crate) const CATALOG: &[Item] = &[", "];")
    items = re.findall(r'^\s*item\(K::(\w+), "([^"]*)", "([^"]*)",.*$', catalog, re.MULTILINE)
    categories = re.findall(STRING, section(mapping, "pub const CATEGORIES:", "];"))
    departments = [(int(category), name) for category, name in re.findall(r'Department \{ category: (\d+), name: ' + STRING + r' \}', section(mapping, "pub const DEPARTMENTS:", "];"))]
    placements = [list(map(int, re.findall(r'\d+', values))) for values in re.findall(r'&\[([0-9, ]*)\], // \d+', section(mapping, "const PLACEMENTS:", "];"))]
    prices = {key: (setting, int(default.replace("_", ""))) for key, setting, default in re.findall(
        r'^\s*(FURNITURE_\w+): "furniture" "([^"]+)" ([\d_]+)', config, re.MULTILINE)}
    if not items or not departments or not categories or len(items) != len(prices) or len(items) != len(placements):
        raise ValueError(f"Incomplete catalog: {len(items)} items, {len(departments)} departments, {len(categories)} categories, {len(prices)} prices, {len(placements)} mappings")
    if len({key for key, _, _ in items}) != len(items) or any(key not in prices for key, _, _ in items):
        raise ValueError("Catalog contains duplicate or unpriced furniture keys")
    if any(not indexes or len(indexes) != len(set(indexes)) or any(i >= len(departments) for i in indexes) for indexes in placements):
        raise ValueError("Department IDs do not cover the catalog in saved order")

    with output.open("w", encoding="utf-8-sig", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["kind_id", "name", "model", "current_department", "current_merged_department", "current_category", "default_price", "config_key", "slots", "proposed_category", "proposed_department", "proposed_additional_placements"])
        for index, (key, name, model) in enumerate(items):
            indexes = placements[index]
            category_index, department = departments[indexes[0]]
            category = categories[category_index]
            additional = " | ".join(f"{categories[departments[i][0]]} > {departments[i][1]}" for i in indexes[1:])
            setting, price = prices[key]
            line = next(line for line in catalog.splitlines() if f"item(K::{key}," in line)
            slots = 2 if ".with(" in line else 1
            writer.writerow([index, name, model, department, department, category, price, setting, slots, "", "", additional])
    print(f"Exported {len(items)} furniture items to {output}")


if __name__ == "__main__":
    main()
