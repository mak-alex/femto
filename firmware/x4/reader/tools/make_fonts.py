"""Build 1-bit X4 glyphs with Pillow 12.3.0 and FreeType 2.14.3."""
import os
from pathlib import Path
from struct import pack

# Set before Pillow initializes FreeType. This TrueType interpreter aligns
# both axes to the pixel grid. Use coverage masks to retain thin diagonals
# and dots when reducing the hinted glyphs to one bit.
os.environ["FREETYPE_PROPERTIES"] = "truetype:interpreter-version=35"
from PIL import Image, ImageFont

HERE = Path(__file__).resolve().parents[1]
ROOT = HERE.parents[2]
UI = ROOT / 'crates/folioink-reader/fonts'
SERIF = ROOT / 'tests/fixtures/DejaVuSerif.ttf'
OUT = HERE / 'fonts'
GLYPHS = ''.join(sorted(
    {chr(x) for x in range(0x20, 0x7f)}
    | {chr(x) for x in range(0xa1, 0x100)}
    | {chr(x) for x in range(0x410, 0x450)}
    | set('ЁёӘәҒғҚқҢңӨөҰұҮүҺһІіЄєЇїҐґЎў‐‑–—‘’“”„…‹›№•←→↑↓₽€₸□')
))

def raster(path, size, threshold):
    face = ImageFont.truetype(str(path), size)
    ink = [int(i >= threshold) * 255 for i in range(256)]
    offsets = bytearray()
    pixels = bytearray()
    glyphs = {}
    for c in GLYPHS:
        mask, (dx, dy) = face.getmask2(c, mode='L', anchor='ls')
        # Trim transparent columns/rows from the blit, not the text advance.
        # Pillow packs 1-bit rows MSB first with zeros in the trailing bits.
        bits = Image.frombytes('L', mask.size, bytes(mask)).point(ink, mode='1')
        left, top, right, bottom = bits.getbbox() or (0, 0, 0, 0)
        data = bytearray(pack('<BbbBB', round(face.getlength(c)), dx + left,
                              dy + top, right - left, bottom - top))
        if right > left:
            data.extend(bits.crop((left, top, right, bottom)).tobytes())
        if bytes(data) not in glyphs:
            glyphs[bytes(data)] = len(pixels)
            pixels.extend(data)
        offsets.extend(pack('<H', glyphs[bytes(data)]))
    return offsets + pixels

if __name__ == '__main__':
    OUT.mkdir(exist_ok=True)
    (OUT/'codes.bin').write_bytes(b''.join(pack('<H', ord(c)) for c in GLYPHS))
    # Small key captions are already double-struck at draw time. On the
    # 24px serif, a lower cutoff preserves the fine strokes of й and ж.
    for name, path, size, threshold in [
        ('caption', UI / 'DejaVuSansUI-Regular.ttf', 17, 103),
        ('ui', UI / 'DejaVuSansUI-Regular.ttf', 22, 72),
        ('title', UI / 'DejaVuSansUI-Bold.ttf', 29, 78),
        ('small', SERIF, 20, 72), ('medium', SERIF, 24, 55), ('large', SERIF, 30, 72)
    ]:
        data = raster(path, size, threshold)
        (OUT / f'{name}.bin').write_bytes(data)
        print(f'{name}: {len(GLYPHS)} glyphs, {len(data)} bytes')
