"""Original procedural illustration. No downloaded images, textures or fonts."""
import math
import random
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

rng = random.Random(217)
w, h = 1020, 720
im = Image.new("RGB", (w, h))
d = ImageDraw.Draw(im)
def blend(a,b,t):
    return tuple(round(x+(y-x)*t) for x,y in zip(a,b))
for y in range(h):
    sky = blend((23,38,64),(226,153,131),min(1,y/450))
    water = blend((155,139,145),(32,64,78),max(0,(y-438)/282))
    d.line((0,y,w,y),fill=sky if y<438 else water)
for _ in range(310):
    x,y=rng.randrange(w),rng.randrange(210)
    if rng.random()>(y/240): d.point((x,y),fill=(191,192,192))
# A partly shadowed planet, thin orbital rings and atmospheric clouds.
planet=Image.new("RGBA",im.size); pd=ImageDraw.Draw(planet)
pd.ellipse((577,68,775,266),fill=(243,203,164,255))
pd.ellipse((548,48,737,244),fill=(174,146,153,255))
pd.arc((538,108,808,228),190,351,fill=(245,214,178,210),width=2)
im=Image.alpha_composite(im.convert("RGBA"),planet);d=ImageDraw.Draw(im)
for _ in range(95):
    x,y=rng.randrange(-120,w),rng.randrange(200,335)
    d.line((x,y,x+rng.randrange(12,120),y),fill=blend((160,130,148),(232,181,160),y/380))
def ridge(base, amp, tone, scale, phase):
    pts=[]
    for x in range(-4,w+6,3):
        y=base+amp*(.48*math.sin(x/scale+phase)+.31*math.sin(x/(scale*.51)+phase)+.15*math.sin(x/(scale*.21))+.07*math.sin(x/13))
        pts.append((x,round(y)))
    d.polygon(pts+[(w,440),(0,440)],fill=tone)
ridge(312,78,(159,132,147),101,.2)
ridge(350,55,(128,119,139),79,2)
ridge(397,49,(89,105,126),84,1)
for _ in range(1500):
    x,y=rng.randrange(w),rng.randrange(443,h)
    col=blend((184,156,147),(62,93,104),(y-443)/277)
    if abs(x-680)<(y-380)*.23 and rng.random()<.48: col=(217,174,144)
    d.line((x,y,x+rng.randrange(2,22),y),fill=col)
# The two remnants of an observatory span the tidal inlet.
for x,y,s in [(246,423,.47),(774,443,.72),(830,456,1.)]:
    def poly(pts,c):d.polygon([(x+int(a*s),y+int(b*s)) for a,b in pts],fill=c)
    poly([(-16,0),(-12,-92),(-5,-123),(5,-112),(9,-5),(17,0)],(55,73,91))
    poly([(-12,-92),(-5,-123),(-4,-3),(-11,-1)],(182,140,126))
    poly([(-35,-87),(-30,-98),(37,-92),(34,-85)],(95,99,112))
def islet(x,y,scale):
    pts=[(-130,0),(-93,-10),(-61,-17),(-21,-14),(3,-24),(42,-18),(72,-13),(115,-3),(138,0)]
    d.polygon([(x+a*scale,y+b*scale) for a,b in pts],fill=(39,63,76))
islet(831,457,1.1);islet(249,426,.65)
def pine(x,y,s,c):
    d.line((x,y,x,y-s),fill=c,width=max(1,int(s/37)))
    for i in range(6):
        yy=y-s+s*.105*i;r=s*(.038+i*.016)
        d.polygon([(x,yy-s*.04),(x+r,yy+s*.21),(x+r*.23,yy+s*.18),(x,yy+s*.2),(x-r,yy+s*.22)],fill=c)
for _ in range(90):
    x=rng.randint(738,916);pine(x,446+int(4*math.sin(x/23)),rng.randint(13,62),(42,66,79))
coast=[(0,395),(83,411),(142,455),(205,479),(244,520),(318,548),(365,607),(401,626),(486,675),(552,720),(0,720)]
d.polygon(coast,fill=(29,53,66))
for _ in range(210):
    x=rng.randrange(-25,282);floor=424+int(x*.61)+rng.randrange(4,70)
    pine(x,floor,rng.randint(20,105),(24,49,60))
d.polygon([(0,553),(74,529),(151,549),(215,602),(321,628),(365,671),(453,720),(0,720)],fill=(21,43,53))
for _ in range(220):
    x=rng.randrange(0,330);y=rng.randrange(588,720)
    if x<y-498:d.line((x,y,x+2,y-rng.randrange(2,8)),fill=(48,68,72))
im.save(Path(__file__).with_name("The quiet observatory.png"),optimize=True)
