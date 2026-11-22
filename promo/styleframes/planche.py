"""Assemble les 6 images fixes en une planche de comparaison (A en haut, B en bas)."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

here = Path(__file__).parent
png = here / "png"
W, H, GAP, LEFT, TOP = 960, 540, 24, 300, 90
rows = [("A", "Salle d'analyse", "a"), ("B", "L'échiquier comme scène", "b")]
cols = [("1-ouverture", "Ouverture"), ("2-heumas", "Heumas"), ("3-fin", "Fin")]
sheet = Image.new("RGB", (LEFT + 3 * W + 3 * GAP, TOP + 2 * H + 2 * GAP + 20), "#0d0e10")
d = ImageDraw.Draw(sheet)
font_dir = Path("C:/Windows/Fonts")
big = ImageFont.truetype(str(font_dir / "segoeuib.ttf"), 64)
mid = ImageFont.truetype(str(font_dir / "segoeui.ttf"), 30)
for ci, (_, label) in enumerate(cols):
    d.text((LEFT + ci * (W + GAP) + 6, 30), label, font=mid, fill="#96938b")
for ri, (letter, name, prefix) in enumerate(rows):
    y = TOP + ri * (H + GAP)
    d.text((40, y + 10), letter, font=big, fill="#6aa5e6" if letter == "A" else "#ecdab9")
    d.text((40, y + 96), name.replace(" comme ", "\ncomme "), font=mid, fill="#e7e5e1", spacing=8)
    for ci, (suffix, _) in enumerate(cols):
        im = Image.open(png / f"{prefix}{suffix}.png").convert("RGB").resize((W, H), Image.LANCZOS)
        sheet.paste(im, (LEFT + ci * (W + GAP), y))
sheet.save(here / "comparaison-A-B.png")
print("comparaison-A-B.png", sheet.size)
