"""Contact sheet: contact.py OUT.png COLUMNS image ..."""
import sys
from PIL import Image

out, columns, *names = sys.argv[1:]
columns = int(columns)
w, h = 1920 // columns, 1200 // columns
sheet = Image.new("RGB", (w * columns, h * -(-len(names) // columns)))
for i, name in enumerate(names):
    sheet.paste(Image.open(name).convert("RGB").resize((w, h), Image.LANCZOS), (i % columns * w, i // columns * h))
sheet.save(out)
