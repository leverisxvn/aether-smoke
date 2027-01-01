"""Six moments in one picture: tools/dawn.py OUT.png [scene | pull]
The first light, or a panel that is pulled out of the strip."""
import pathlib, sys, tempfile
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from PIL import Image
from preview import render

out, what = pathlib.Path(sys.argv[1]), sys.argv[2] if len(sys.argv) > 2 else "0"
if what == "pull":
    each = [("--usage-preview", f"--reveal={t}") for t in (0.14, 0.3, 0.46, 0.62, 0.82)]
    each.append(("--usage-preview",))
else:
    each = [(f"--preset={what}", f"--dawn={t}") for t in (0.25, 0.55, 0.9, 1.3, 1.8, 3.2)]
sheet = Image.new("RGB", (1920, 808), (12, 12, 12))
with tempfile.TemporaryDirectory() as folder:
    for i, flags in enumerate(each):
        said = render(pathlib.Path(folder), str(i), ["--desktop-native-preview", "--rest", *flags])
        assert "FAILED" not in said, said
        with Image.open(pathlib.Path(folder, f"{i}.png")) as im:
            # A panel is looked at from closer.
            im = im.crop((240, 450, 1440, 1200)) if what == "pull" else im
            sheet.paste(im.resize((640, 400), Image.LANCZOS), (i % 3 * 640, i // 3 * 408))
sheet.save(out)
