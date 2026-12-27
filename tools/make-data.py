#!/usr/bin/env python3
"""Builds data/items.json (item id -> name, kind) from the lists in data/sources.

goods*.json               tlicompanion.com game data API, `entities/goods` (values CC0; names are the game's own)
tli-tracker-items.json    ArtemNA/tli-tracker (MIT), itself from sattatracker (MIT)
seen-in-the-game.json     read off the game's own item boxes, for what neither list has
"""
import glob, json, pathlib

here = pathlib.Path(__file__).resolve().parent.parent / "data"
out = {}
for id, x in json.load(open(here / "sources/tli-tracker-items.json", encoding="utf-8")).items():
    out[id] = [x["n"], x["c"]]
kinds = {"Beacon": "beacon", "Compass": "compass", "Season Compass": "compass", "Probe": "probe", "Fuel": "currency"}
for f in sorted(glob.glob(str(here / "sources/goods*.json"))):
    for x in json.load(open(f, encoding="utf-8"))["items"]:
        kind = kinds.get(x.get("type"), out.get(x["id"], ["", "other"])[1])
        out[x["id"]] = [x["name"], kind]
for id, x in json.load(open(here / "sources/seen-in-the-game.json", encoding="utf-8")).items():
    out.setdefault(id, x)
out = {k: out[k] for k in sorted(out, key=int)}
(here / "items.json").write_text(json.dumps(out, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
print(len(out), "items")
