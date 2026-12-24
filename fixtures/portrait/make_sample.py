"""Generate original straight-alpha RGBA8 swatches with a vertical registration mark."""
from pathlib import Path
from PIL import Image, ImageDraw

im = Image.new("RGBA", (464, 920))
draw = ImageDraw.Draw(im)
for i, a in enumerate((0, 64, 128, 255)):
    draw.rectangle((116*i, 0, 116*(i+1)-1, 919), fill=(201, 88, 52, a))
draw.ellipse((140, 320, 320, 530), fill=(55, 177, 205, 170))
im.save(Path(__file__).with_name("Straight alpha study.png"))
