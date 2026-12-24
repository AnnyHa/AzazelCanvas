"""Rebuild synthetic reference plates locally. Only the rendered PNGs ship."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).parent
font = ImageFont.truetype("arialbd.ttf", 21)
for name, label, accent in (
    ("echo", "E / ECHO", "#a5e397"),
    ("weapon", "W / WEAPON", "#ffcb59"),
    ("overview", "O / OVERVIEW", "#78ecf0"),
    ("chain", "R / CHAIN", "#c5a5ed"),
):
    img = Image.new("RGBA", (512, 944))
    draw = ImageDraw.Draw(img)
    draw.rectangle((0, 0, 511, 943), fill=(14, 48, 53, 140), outline=accent, width=5)
    draw.text((505, 8), label, font=font, anchor="rt", fill=accent,
              stroke_width=1, stroke_fill="black")
    for y in (236, 472, 708):
        draw.line((0, y, 511, y), fill=(191, 227, 218, 120), width=2)
    img.save(root / f"{name}.png")
