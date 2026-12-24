"""Rebuild two original, synthetic local-art bundles without external dependencies."""
import hashlib
import json
import struct
import zlib
from pathlib import Path
from zipfile import ZIP_STORED, ZipFile, ZipInfo

def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

for slug, character, title, sky, sun, ground in [
    ("maris", "Maris", "Copper inlet", (44, 66, 94), (234, 173, 100), (108, 61, 69)),
    ("nereid", "Nereid", "Jade harbor", (39, 101, 112), (161, 220, 187), (32, 54, 72)),
]:
    w, h = 320, 180
    raw = bytearray()
    for y in range(h):
        raw.append(0)
        for x in range(w):
            raw.extend(ground if y > 115 + abs(x - 180) // 7 else sun if (x - 96)**2 + (y - 72)**2 < 38**2 else sky)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
    manifest = dict(format="azazel.local-art.v1", pack_id=slug, version="1", character=character, asset_id="cover", title=title, target_id="shared-loading", source="Sources/background.png", sha256=hashlib.sha256(png).hexdigest())
    with ZipFile(Path(__file__).with_name(character + ".zip"), "w", ZIP_STORED) as archive:
        for name, data in [("local-art.json", json.dumps(manifest).encode()), (manifest["source"], png)]:
            archive.writestr(ZipInfo(name), data)
