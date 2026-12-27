#!/usr/bin/env python3
"""Collects the licence of everything that ends up in the app into data/licences.txt. Run it after changing what the app is
made of: `python3 tools/licences.py` (needs cargo, and `npm install` in ui/)."""
import json, re, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "x86_64-pc-windows-gnu"
NAMES = re.compile(r"^(licen[cs]e|copying|notice|unlicense|copyright)", re.I)

def texts(folder: Path, expression: str) -> list[str]:
    files = sorted(f for f in folder.iterdir() if f.is_file() and NAMES.match(f.name) and f.suffix.lower() not in {".rs", ".html", ".json"}) if folder.is_dir() else []
    if folder.is_dir() and not files:
        files = sorted(f for d in ("LICENSES", "licenses", "license") if (folder / d).is_dir() for f in (folder / d).iterdir() if f.is_file())
    # Where we may choose, MIT is the shortest one to follow.
    if " AND " not in expression and "MIT" in expression:
        files = [f for f in files if "mit" in f.name.lower()] or files
    return [f.read_text(errors="replace").replace("\r\n", "\n").strip() for f in files]

def crates():
    m = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--filter-platform", TARGET], cwd=ROOT, check=True, capture_output=True, text=True).stdout)
    packages = {p["id"]: p for p in m["packages"]}
    nodes = {n["id"]: n for n in m["resolve"]["nodes"]}
    todo, seen = [p["id"] for p in m["packages"] if p["name"] == "hideout"], set()
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    for p in sorted((packages[i] for i in seen), key=lambda p: p["name"]):
        if p["source"]:
            yield p["name"], p["version"], p.get("license") or "", p.get("repository") or "", Path(p["manifest_path"]).parent, p.get("authors") or []

def npm():
    modules = ROOT / "ui/node_modules"
    todo, seen = list(json.loads((ROOT / "ui/package.json").read_text())["dependencies"]), set()
    while todo:
        n = todo.pop()
        if n in seen:
            continue
        seen.add(n)
        p = json.loads((modules / n / "package.json").read_text())
        todo += list(p.get("dependencies") or {})
        repo = p.get("repository") or ""
        author = p.get("author") or ""
        yield n, p["version"], p.get("license") or "", repo if isinstance(repo, str) else repo.get("url", ""), modules / n, [author if isinstance(author, str) else author.get("name", "")]

def main():
    out = ["Hideout is free software under the GNU General Public License, version 3. Its text is at the end of this file.",
           "", "It has parts in it that others made and gave away. Each one, with its licence:", ""]
    borrowed = [
        ("vorax-solver-rs, by DinoRaos, tidewarden and Moebing", "https://github.com/DinoRaos/vorax-solver-rs", ROOT / "vendor/vorax-solver-rs/LICENSE"),
        ("SmartTorch, by lauhinsnsd-dotcom", "https://github.com/lauhinsnsd-dotcom/SmartTorch", ROOT / "docs/licences/SmartTorch.txt"),
        ("tli-tracker, by ArtemNA", "https://github.com/ArtemNA/tli-tracker", ROOT / "docs/licences/tli-tracker.txt"),
        ("WebView2 loader, by Microsoft", "https://www.nuget.org/packages/Microsoft.Web.WebView2", ROOT / "docs/licences/webview2-loader.txt"),
        ("mingw-w64 runtime", "https://www.mingw-w64.org", ROOT / "docs/licences/mingw-w64.txt"),
    ]
    out += ["Warden, by arcasti (https://github.com/arcasti/tli-warden), and TLI Blessing Helper, by Apheliops",
            "(https://github.com/Apheliops/TLI-Blessing): GNU General Public License, version 3, at the end of this file.",
            "TLI Companion's game data (https://tlicompanion.com/api): public domain (CC0).", ""]
    groups: dict[str, tuple[str, list[str]]] = {}
    without = []
    for name, url, file in borrowed:
        groups[name] = (file.read_text().strip(), [f"{name}\n{url}"])
    for name, version, expression, repo, folder, authors in [*npm(), *crates()]:
        label = f"{name} {version} ({expression or 'see below'}) {repo}".strip()
        found = texts(folder, expression)
        if not found:
            without.append(f"{label} {', '.join(a for a in authors if a)}".strip())
        for t in found:
            groups.setdefault(re.sub(r"\s+", " ", t), (t, []))[1].append(label)
    for text, names in groups.values():
        out += ["-" * 100, *dict.fromkeys(names), "", text, ""]
    out += ["-" * 100, "These say their licence by name only:", "", *without, ""]
    out += ["-" * 100, "The Rust standard library (https://github.com/rust-lang/rust): MIT or Apache-2.0", "", "=" * 100, (ROOT / "LICENSE").read_text().strip(), ""]
    file = ROOT / "data/licences.txt"
    file.write_text("\n".join(out))
    print(f"{file.relative_to(ROOT)}: {len(groups)} texts, {len(without)} by name only, {file.stat().st_size // 1024} KB")
    for w in without:
        print("  by name only:", w, file=sys.stderr)

main()
