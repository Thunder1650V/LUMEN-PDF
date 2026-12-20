"""Check live face transmission and edge refraction on an interactive Windows desktop."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def check(exe, theme, finish):
    with tempfile.TemporaryDirectory(prefix="lumen-optics-") as temp:
        folder = Path(temp)
        (folder / "live").touch()
        prefs = dict(performance=1, theme=theme, material=0, live_desktop=True,
                     tint=134, refraction=14.0, finish=finish, restore=False)
        (folder / "settings.json").write_text(json.dumps(prefs), encoding="utf-8")
        env = dict(os.environ, LUMEN_TEST_DIR=temp, LUMEN_RUST_DATA=temp)
        subprocess.run([exe, exe.with_name("Welcome.pdf")], cwd=temp, env=env,
                       check=True, timeout=18)
        data = json.loads((folder / "optics.json").read_text())
    red, blue, bent, flat, fallback = data
    assert all("active" in sample[2] for sample in data[:4]), data
    assert "Windows blur" in fallback[2], data
    for point in (0, 1):
        assert red[point][0] - blue[point][0] > 30, data
        assert blue[point][2] - red[point][2] > 30, data
    assert max(abs(a - b) for a, b in zip(bent[0], flat[0])) > 35, data
    assert max(abs(a - b) for a, b in zip(bent[1], flat[1])) < 10, data
    print(json.dumps(dict(theme=theme, finish=finish, samples=data)), flush=True)


if __name__ == "__main__":
    for theme, finish in [(3, 0), (1, 0), (3, 1), (3, 2)]:
        check(Path(sys.argv[1]).resolve(strict=True), theme, finish)
