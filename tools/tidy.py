"""Keeps the folder small. Runs after every release, or by hand: tools/tidy.py [--dry]

What a build can make again is cleared when it has grown. Old releases and old
pictures go to the Recycle Bin, never away for good. Every version leaves its
sources behind, packed, about a quarter of a megabyte each.
"""
import hashlib, io, re, subprocess, sys, tarfile
from pathlib import Path

ROOT = Path(__file__).parents[1]
GB = 1 << 30
# Releases that the documents still talk about.
NAMED = {"0.18.1", "0.22.0"}
# How large what cargo made may become. One clean build of everything is 0.8 GB.
CACHES = {"target": 3 * GB, "out/clippy": 1 * GB}
SOURCES = ["src", "tools", "docs", "assets", "blood", "setup", "build.rs", "Cargo.toml", "Cargo.lock", "README.md"]


def size(path):
    return sum(p.stat().st_size for p in path.rglob("*") if p.is_file()) if path.is_dir() else path.stat().st_size


def recycle(paths):
    """To the Recycle Bin of Windows, from where everything can be put back."""
    script = (
        "Add-Type -AssemblyName Microsoft.VisualBasic;"
        "$f=[Microsoft.VisualBasic.FileIO.FileSystem];"
        "foreach($p in [Console]::In.ReadToEnd().Split([char]10)){$p=$p.Trim();if(!$p){continue}"
        "if(Test-Path -LiteralPath $p -PathType Container){$f::DeleteDirectory($p,'OnlyErrorDialogs','SendToRecycleBin')}"
        "else{$f::DeleteFile($p,'OnlyErrorDialogs','SendToRecycleBin')}}"
    )
    lines = "\n".join(map(str, paths))
    subprocess.run(["powershell", "-NoProfile", "-Command", script], input=lines, text=True, encoding="utf8", check=True)


def order(version):
    return tuple(map(int, version.split(".")))


def keep_sources(version):
    """One archive for a version, read back before it counts."""
    to = ROOT / "out/sources" / f"{version}.tar.xz"
    to.parent.mkdir(exist_ok=True)
    files = {}
    for name in SOURCES:
        at = ROOT / name
        for p in sorted(at.rglob("*")) if at.is_dir() else [at] if at.exists() else []:
            # Pictures of the documents stay where they are.
            if p.is_file() and "__pycache__" not in p.parts and p.suffix not in (".png", ".mp4", ".gif"):
                files[p.relative_to(ROOT).as_posix()] = p.read_bytes()
    with tarfile.open(to, "w:xz") as tar:
        for name, data in files.items():
            info = tarfile.TarInfo(name)
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))
    with tarfile.open(to) as tar:
        for m in tar:
            assert hashlib.sha256(tar.extractfile(m).read()).digest() == hashlib.sha256(files.pop(m.name)).digest(), m.name
    assert not files
    return to


def main():
    dry = "--dry" in sys.argv
    before = size(ROOT)
    version = re.search(r'^version = "(.*)"', (ROOT / "Cargo.toml").read_text("utf8"), re.M)[1]
    dist = ROOT / "dist"
    known = {m[1] for p in dist.iterdir() if (m := re.search(r"^(?:Aether-Smoke-)?(\d+\.\d+\.\d+)", p.name))}
    new = sorted(known, key=order)[-2:]
    old = [
        p for p in dist.iterdir()
        if (m := re.search(r"^(?:Aether-Smoke-)?(\d+\.\d+\.\d+)", p.name)) and m[1] not in {*new, *NAMED}
    ]
    old += [p for p in (ROOT / "out").glob("look*") if p.is_dir()]
    for p in old:
        print(f"{size(p) / 2**20:8.1f} MB to the Recycle Bin: {p.relative_to(ROOT)}")
    full = [n for n, most in CACHES.items() if (ROOT / n).exists() and size(ROOT / n) > most]
    for n in full:
        print(f"{size(ROOT / n) / 2**20:8.1f} MB of build cache to clear: {n}")
    if dry:
        return
    at = keep_sources(version)
    print(f"{at.stat().st_size / 2**20:8.2f} MB sources of {version}: {at.relative_to(ROOT)}")
    if old:
        recycle(old)
    for n in full:
        subprocess.run(["cargo", "clean", "--target-dir", n], cwd=ROOT, check=True)
    after = size(ROOT)
    print(f"the folder: {before / GB:.2f} GB -> {after / GB:.2f} GB")


main()
