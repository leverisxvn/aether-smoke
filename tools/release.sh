#!/bin/sh
# Pictures, package, and the checks of both. Documents are written before this.
#   tools/release.sh 36
cd "$(dirname "$0")/.." || exit 1
export PYTHONUTF8=1
out=results/os$1; P=--desktop-native-preview,--rest; N=--desktop-native-preview
mkdir -p "$out" out/quick
# The strip shows the apps of Aether when they lie beside it.
cp target/release/aether-app.exe "target/release/Aether App.exe"
python tools/preview.py "$out" scene-suong=$P scene-tinh=$P,--preset=1 scene-than=$P,--preset=2 scene-rang=$P,--preset=3 scene-vuc=$P,--preset=4 scene-dawn=$P,--dawn=.55 scene-carried=$P,--haul-x=-52,--haul-y=-18 scene-tow=$P,--tow=1.25 scene-change=$P,--change=2,--after=0.8 scene-start=$N,--start-preview scene-tray=$N,--tray-preview scene-en-tray=$N,--rest,--tray-preview,--sub=5,--english scene-en-files=$N,--rest,--files-preview,--marks=3,--english scene-en-today=$N,--rest,--today-preview,--english scene-today=$N,--today-preview scene-files=$N,--files-preview,--marks=3 scene-naming=$N,--files-preview,--naming=Khói scene-island=$N,--island-preview scene-usage=$P,--usage-preview scene-vitals=$P,--vitals-preview scene-ledger=$N,--rest,--vitals-preview,--sub=7,--blown scene-contrast=$N,--rest,--tray-preview,--high-contrast scene-contrast-light=$N,--rest,--today-preview,--high-contrast-light scene-large=$N,--rest,--tray-preview,--text-scale=150 scene-hello=$N,--rest,--tray-preview,--sub=11 scene-dry=$P,--wet=20 scene-wet=$P,--wet=95 scene-still=$N,--rest,--static-desktop,--start-preview scene-guests=$N,--rest,--tray-preview,--sub=10 scene-boot=$N,--rest,--vitals-preview,--sub=8 scene-weights=$P,--weights scene-halo=$N,--hand=1500:760 scene-waft=$N,--tray-preview,--reveal=.62,--gone,--seed=19 scene-stir=$P,--stir=160 scene-touch=$P,--touch scene-breath=$P,--breath=.5 scene-keep=$P,--keep-preview,--tab=5 scene-words=$N,--rest,--keep-preview,--tab=4 scene-shots=$N,--rest,--keep-preview,--tab=6 scene-desks=$N,--desks-preview scene-flight=$P,--flight=0.62 scene-gather=$P,--flight=0.52,--gather scene-find=$N,--start-preview,--query=ban scene-rise=$P,--weave=0.22,--plan=3,--cell=1,--held scene-weave=$P,--weave=1.4,--plan=3,--cell=1,--held scene-five=$P,--weave=1.4,--plan=8,--cell=0 scene-melt=$P,--weave=1.4,--plan=3,--cell=1,--gone=0.45 >out/quick/pictures.txt 2>&1 || { echo "FAIL pictures"; exit 1; }
python tools/apps_pictures.py "$out" || { echo "FAIL app pictures"; exit 1; }
python tools/dawn.py "$out/dawn.png" && python tools/dawn.py "$out/pull.png" pull || { echo "FAIL dawn"; exit 1; }
python tools/package.py --keep-old --keep-cache >out/quick/package.txt 2>&1 || { tail -5 out/quick/package.txt; echo "FAIL package"; exit 1; }
tail -2 out/quick/package.txt
python tools/test-release.py | tail -1
cat "$out/upgrade-test.txt"
v=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
for p in "Aether Bar" "Aether Shell" "Aether App"; do
  # Linking the same code again changes its time stamp and its number, 24 bytes or so.
  n=$(cmp -l "dist/$v/Core/$p.exe" "out/shell/$p.exe" 2>&1 | wc -l)
  if [ "$n" -le 32 ] && [ "$(stat -c %s "dist/$v/Core/$p.exe")" = "$(stat -c %s "out/shell/$p.exe")" ]; then echo "PASS $p is the one that was tested"; else echo "FAIL $p is not the one that was tested"; fi
done
python - "$v" <<'PY'
import getpass,sys,zipfile
from pathlib import Path
who=[x for n in (getpass.getuser(),) for x in (f'Users\\{n}\\'.lower().encode(),f'Users/{n}/'.lower().encode(),f'Users\\{n}\\'.lower().encode('utf-16-le'))]
files=[p for p in Path('dist',sys.argv[1]).rglob('*') if p.is_file()]+[p for p in Path('dist').glob(f'*{sys.argv[1]}*') if p.is_file()]
bad=[]
for p in files:
    parts=[p.read_bytes()]
    if zipfile.is_zipfile(p) and p.suffix=='.zip':
        with zipfile.ZipFile(p) as z:parts+=[z.read(n) for n in z.namelist()]
    if any(w in d.lower() for d in parts for w in who):bad.append(p.name)
print('FAIL account name in '+', '.join(bad) if bad else f'PASS no account name in {len(files)} files')
PY
python - <<'PY'
import re,sys
from pathlib import Path
from urllib.parse import unquote
bad=0
for f in ("README.md","docs/guide.en.md","docs/40-condensate.md","docs/42-ke-hoach.md","docs/44-dinh-huong.md","docs/45-ung-dung.md","docs/condensate.html"):
    p=Path(f);t=p.read_text(encoding='utf8')
    for l in re.findall(r'\]\(([^)#\s]+)|(?:src|href)="([^"#]+)"',t):
        l=l[0] or l[1]
        if not l.startswith(('http','ms-')) and not (p.parent/unquote(l.split('#')[0])).exists():print('MISSING',f,l);bad=1
print('FAIL links' if bad else 'PASS links')
PY
python tools/tidy.py
