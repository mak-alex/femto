"""Build the checked-in X4 1-bit glyphs from the repository's DejaVu faces."""
from pathlib import Path
from struct import pack
from PIL import ImageFont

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

def raster(path, size):
    face = ImageFont.truetype(str(path), size)
    offsets = bytearray()
    pixels = bytearray()
    glyphs = {}
    for c in GLYPHS:
        mask, (dx, dy) = face.getmask2(c, mode='L', anchor='ls')
        w, h = mask.size
        data = bytearray(pack('<BbbBB', round(face.getlength(c)), dx, dy, w, h))
        for y in range(h):
            for start in range(0, w, 8):
                byte = 0
                for x in range(start, min(start + 8, w)):
                    if mask[y*w+x] >= 103:
                        byte |= 0x80 >> (x-start)
                data.append(byte)
        if bytes(data) not in glyphs:
            glyphs[bytes(data)] = len(pixels)
            pixels.extend(data)
        offsets.extend(pack('<H', glyphs[bytes(data)]))
    return offsets + pixels

if __name__ == '__main__':
    OUT.mkdir(exist_ok=True)
    (OUT/'codes.bin').write_bytes(b''.join(pack('<H', ord(c)) for c in GLYPHS))
    for name, path, size in [
        ('caption', UI / 'DejaVuSansUI-Regular.ttf', 17),
        ('ui', UI / 'DejaVuSansUI-Regular.ttf', 22),
        ('title', UI / 'DejaVuSansUI-Bold.ttf', 29),
        ('small', SERIF, 20), ('medium', SERIF, 24), ('large', SERIF, 30)
    ]:
        data = raster(path, size)
        (OUT / f'{name}.bin').write_bytes(data)
        print(f'{name}: {len(GLYPHS)} glyphs, {len(data)} bytes')
