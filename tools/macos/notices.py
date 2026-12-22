"""Collect license files from the locked dependency graph without shipping local paths."""
import json
from pathlib import Path
import re
import sys

metadata = json.load(sys.stdin)
packages = {p["id"]: p for p in metadata["packages"]}
nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
queue = [i for i, p in packages.items() if p["name"] in ("rera21-desktop", "rera21-asset-tool")]
seen = set()
while queue:
    key = queue.pop()
    if key in seen:
        continue
    seen.add(key)
    for dep in nodes[key]["deps"]:
        if any(kind["kind"] != "dev" for kind in dep["dep_kinds"]):
            queue.append(dep["pkg"])

print("RERA21 desktop dependencies for Apple Silicon")
print("Package metadata, author credits and license files from the local Cargo cache.")
for key in sorted(seen):
    p = packages[key]
    if not p["source"]:
        continue
    root = Path(p["manifest_path"]).parent
    print("\n" + "-" * 75)
    print(p["name"], p["version"], "·", p["license"] or "See license file")
    print(f'https://crates.io/crates/{p["name"]}/{p["version"]}')
    if p["repository"]:
        print(p["repository"])
    if p["authors"]:
        print(", ".join(p["authors"]))
    texts = []
    for file in sorted(root.iterdir()):
        if not re.match(r"^(licen[cs]e|notice|copying|copyright|unlicense)", file.name, re.I):
            continue
        if file.is_file():
            texts.append(file)
        elif file.is_dir():
            texts.extend(child for child in sorted(file.iterdir()) if child.is_file())
    for file in texts:
        print("\n" + str(file.relative_to(root)) + "\n")
        print(file.read_text(encoding="utf-8", errors="replace").strip())
    if not texts and "MIT" in (p["license"] or ""):
        print("\nMIT License\n")
        print(Path("LICENSE").read_text().split("\n", 4)[4].strip())
