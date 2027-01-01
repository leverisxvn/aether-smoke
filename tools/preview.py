"""Render desktop previews with the real renderer, several at a time.

usage: preview.py OUT_DIR name=flag,flag ...   (raw frames become PNG)
"""
import concurrent.futures, pathlib, subprocess, sys, time
from PIL import Image

ROOT = pathlib.Path(__file__).parents[1]
EXE = ROOT / "target/release/aether-lab.exe"


def render(out, name, flags):
    start = time.time()
    run = subprocess.run([EXE, "--stream-bar", "--desktop-preview", *flags], capture_output=True, timeout=60)
    size = (1920, 1200) if "--desktop-native-preview" in flags else (1280, 720)
    for f in flags:  # --screen=3840x2160x192, any other screen
        if f.startswith("--screen="):
            size = tuple(map(int, f[9:].split("x")[:2]))
    if run.returncode or len(run.stdout) != size[0] * size[1] * 4:
        return f"{name}: FAILED {run.returncode} {len(run.stdout)} {run.stderr[-400:]!r}"
    image = Image.frombuffer("RGB", size, run.stdout, "raw", "BGRX", 0, 1)
    image.save(out / f"{name}.png")
    return f"{name}: {time.time() - start:.1f}s"


if __name__ == "__main__":
    out = pathlib.Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    jobs = [a.split("=", 1) for a in sys.argv[2:]]
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for line in pool.map(lambda j: render(out, j[0], [f for f in j[1].split(",") if f]), jobs):
            print(line)
