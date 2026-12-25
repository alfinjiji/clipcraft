#!/usr/bin/env python3
"""Collects the licences of everything the engine is built from into the app.

Run after changing dependencies: engine/licences.py
Each part is a line of names, then the text; parts are separated by a line of =====.
"""
import json, pathlib, re, subprocess

here = pathlib.Path(__file__).resolve().parent
tree = subprocess.run(
    ["cargo", "tree", "--locked", "--edges", "normal", "--prefix", "none", "--format", "{p}", "--target", "all"],
    cwd=here, check=True, capture_output=True, text=True).stdout
used = {tuple(line.split()[:2]) for line in tree.splitlines()}
meta = json.loads(subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1"],
                                 cwd=here, check=True, capture_output=True).stdout)
parts, none = {}, {}
for p in meta["packages"]:
    if p["name"] == "clipcraft_engine" or (p["name"], "v" + p["version"]) not in used:
        continue
    root = pathlib.Path(p["manifest_path"]).parent
    files = [f for f in sorted(root.iterdir()) if f.is_file() and re.match(r"(?i)(licen[sc]e|copying|notice|copyright)", f.name)]
    texts = {f.read_text(errors="replace").strip() for f in files}
    for t in texts:
        parts.setdefault(t, set()).add(p["name"])
    if not texts:
        none.setdefault(p["license"] or "see the package", set()).add(p["name"])
for terms, names in none.items():
    parts["Used under these terms: " + terms] = names
extra = here / "licences"
for f in sorted(extra.iterdir()):
    names, text = f.read_text().split("\n", 1)
    parts.setdefault(text.strip(), set()).update(names.split(", "))
out = [", ".join(sorted(n)) + "\n" + t for t, n in parts.items()]
to = here.parent / "app/assets/licences.txt"
to.write_text("\n=====\n".join(sorted(out)) + "\n")
print(len(out), "licences,", to.stat().st_size, "bytes")
