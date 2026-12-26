"""Write the PID metro inventory beside this script using only the standard library."""
import csv
import io
import sys
import zipfile
from collections import Counter, defaultdict
from pathlib import Path


def inventory(archive):
    def read(name):
        with archive.open(name + ".txt") as raw:
            return list(csv.DictReader(io.TextIOWrapper(raw, encoding="utf-8-sig")))

    feed = read("feed_info")[0]
    levels = {r["level_id"]: r["level_id"].split("L")[0] for r in read("levels")}
    names = defaultdict(set)
    stops = {}
    counts = defaultdict(Counter)
    for group in levels.values():
        counts[group]["levels"] += 1
    for row in read("stops"):
        group = levels.get(row["level_id"])
        if group is None:
            continue
        stops[row["stop_id"]] = group
        if row["location_type"] == "0":
            names[group].add(row["stop_name"])
        if row["location_type"] == "2":
            counts[group]["exits"] += 1

    for row in read("pathways"):
        group = stops[row["from_stop_id"]]
        if group != stops[row["to_stop_id"]]:
            raise ValueError(f"Check cross-station pathway {row['pathway_id']}")
        counts[group][row["pathway_mode"]] += 1
        counts[group]["total"] += 1

    lines = [
        "# Síť metra podle PID",
        "",
        "[Wiki](README.md) · [Zdroje a postup obnovy](sources.md)",
        "",
        f"Platnost GTFS od {feed['feed_start_date']} do {feed['feed_end_date']} (RRRRMMDD). "
        "Vstupy jsou body typu 2. Úrovně zahrnují povrch, pokud jej PID uvádí. "
        "Poslední čtyři sloupce počítají záznamy pathways, nikoli fyzická zařízení. "
        "Celkem zahrnuje i chodby a tarifní hranice. Nula znamená, že v této verzi chybí příslušný záznam.",
        "",
        "| Stanice | Uzlové ID | Úrovně | Vstupy | Schody | Eskalátory | Výtahy | Celkem |",
        "|---|---|---:|---:|---:|---:|---:|---:|",
    ]
    for group in sorted(counts, key=lambda g: sorted(names[g])):
        if len(names[group]) != 1:
            raise ValueError(f"Check station names for {group}: {names[group]}")
        name = next(iter(names[group]))
        if group == "U476":
            name = f"[{name}](namesti-miru.md)"
        lines.append(f"| {name} | {group} | " + cells(counts[group]))
    lines.append(f"| **{len(counts)} stanic** | | " + cells(sum(counts.values(), Counter())))
    return "\n".join(lines) + "\n"


def cells(count):
    return " | ".join(str(count[k]) for k in ("levels", "exits", "2", "4", "5", "total")) + " |"


if __name__ == "__main__":
    with zipfile.ZipFile(sys.argv[1]) as archive:
        Path(__file__).with_name("network.md").write_text(inventory(archive), encoding="utf-8", newline="\n")
