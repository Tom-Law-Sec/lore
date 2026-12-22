"""Collect the licence texts of every Rust crate that ships in a release.

Run after changing dependencies, from the repository root:
    python3 scripts/third_party_licenses.py
Trunk copies the result into the web app, so the server bundle and the Android
app both carry it. Hand-kept notices live in scripts/third_party_notices.txt.
"""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "lore-web/public/licenses/THIRD_PARTY_LICENSES.txt"
SHIPPED = [
    ("Cargo.toml", "lore-api", "x86_64-unknown-linux-gnu"),
    ("Cargo.toml", "lore-web", "wasm32-unknown-unknown"),
    ("src-tauri/Cargo.toml", "", "aarch64-linux-android"),
]


def shipped(manifest, root_name, target):
    data = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked",
         "--filter-platform", target, "--manifest-path", str(ROOT / manifest)],
        encoding="utf-8"))
    packages = {p["id"]: p for p in data["packages"]}
    nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
    start = [i for i, p in packages.items()
             if p["source"] is None and root_name in ("", p["name"])]
    seen, queue = set(), start
    while queue:
        node = queue.pop()
        if node in seen:
            continue
        seen.add(node)
        # Build and test dependencies are not in the released files.
        queue += [d["pkg"] for d in nodes[node]["deps"]
                  if any(k["kind"] is None for k in d["dep_kinds"])]
    return [packages[i] for i in seen if packages[i]["source"]]


def texts(package):
    folder = Path(package["manifest_path"]).parent
    names = ("license", "licence", "copying", "notice", "unlicense", "copyright")
    return [f.read_text(encoding="utf-8", errors="replace").strip()
            for f in sorted(folder.iterdir())
            if f.is_file() and f.name.lower().startswith(names)]


def main():
    crates = {(p["name"], p["version"]): p for job in SHIPPED for p in shipped(*job)}
    by_text, bare = {}, []
    for (name, version), package in sorted(crates.items()):
        label = f"{name} {version} ({package['license'] or 'see text'})"
        found = texts(package)
        if not found:
            bare.append(f"{label} {package['repository'] or ''}".strip())
        for text in found:
            by_text.setdefault(text, []).append(label)
    rule = "=" * 78
    parts = [(ROOT / "scripts/third_party_notices.txt").read_text(encoding="utf-8").strip()]
    if bare:
        parts.append("Rust crates that publish no licence file. Each states the licence named here,\n"
                     "and the texts of those licences appear elsewhere in this file.\n\n" + "\n".join(bare))
    parts += ["\n".join(labels) + "\n\n" + text for text, labels in by_text.items()]
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text(f"\n\n{rule}\n".join(parts) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(crates)} crates, {len(by_text)} texts, {len(bare)} without a file", file=sys.stderr)


if __name__ == "__main__":
    main()
