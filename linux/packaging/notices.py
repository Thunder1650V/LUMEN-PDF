"""Collect notices from the locked dependencies actually linked by this target."""
import json
import pathlib
import subprocess
import sys

def cargo(*args):
    return subprocess.check_output(["cargo", *args, "--locked"], text=True)

target = "x86_64-unknown-linux-gnu"
meta = json.loads(cargo("metadata", "--format-version=1", "--filter-platform", target))
used = set(cargo("tree", "--target", target, "-e", "normal", "--prefix", "none",
                 "--format", "{p}").replace(" (*)", "").splitlines())
with pathlib.Path(sys.argv[1]).open("w", encoding="utf-8") as out:
    for pkg in meta["packages"]:
        label = pkg["name"] + " v" + pkg["version"]
        if label not in used:
            continue
        folder = pathlib.Path(pkg["manifest_path"]).parent
        print("\n" + "=" * 64, label, pkg["repository"] or "", pkg["license"] or "", sep="\n", file=out)
        candidates = {p for p in folder.iterdir() if p.name.upper().startswith(("LICENSE","COPYING","NOTICE","LICENCE","COPYRIGHT"))}
        if pkg["license_file"]:
            candidates.add(folder / pkg["license_file"])
        if not candidates:
            print("No separate license file in", label, file=sys.stderr)
        for p in sorted(candidates):
            for f in ([p] if p.is_file() else sorted(p.rglob("*"))):
                if f.is_file():
                    print(f.read_text(encoding="utf-8", errors="replace"), file=out)
