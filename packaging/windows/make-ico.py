#!/usr/bin/env python3
"""Gera assets/brand/mirax.ico a partir dos PNGs de assets/brand/png/.

Tamanhos 16, 24, 32, 48 e 64 entram como bitmaps de 32 bits (BGRA, o
formato clássico, aceito por qualquer ferramenta: rc.exe, Inno Setup,
Explorer); 128 e 256 entram como PNG (padrão desde o Windows Vista).

Só biblioteca padrão (zlib + struct). Uso, na raiz do repositório:

    python3 packaging/windows/make-ico.py
"""

import struct
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PNG_DIR = ROOT / "assets" / "brand" / "png"
OUT = ROOT / "assets" / "brand" / "mirax.ico"
BMP_SIZES = [16, 24, 32, 48, 64]
PNG_SIZES = [128, 256]


def read_png_rgba(path):
    """Decodifica um PNG RGBA de 8 bits, não entrelaçado (os da marca)."""
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        sys.exit(f"{path}: não é PNG")
    pos, idat, header = 8, b"", None
    while pos < len(data):
        (length,) = struct.unpack(">I", data[pos : pos + 4])
        kind = data[pos + 4 : pos + 8]
        body = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat += body
        elif kind == b"IEND":
            break
    width, height, depth, color, _, _, interlace = header
    if (depth, color, interlace) != (8, 6, 0):
        sys.exit(f"{path}: esperado RGBA 8 bits não entrelaçado")
    raw = zlib.decompress(idat)
    stride, bpp = width * 4, 4
    rows, prev, i = [], bytearray(stride), 0
    for _ in range(height):
        kind = raw[i]
        line = bytearray(raw[i + 1 : i + 1 + stride])
        i += 1 + stride
        for x in range(stride):
            a = line[x - bpp] if x >= bpp else 0
            b = prev[x]
            c = prev[x - bpp] if x >= bpp else 0
            if kind == 1:
                line[x] = (line[x] + a) & 0xFF
            elif kind == 2:
                line[x] = (line[x] + b) & 0xFF
            elif kind == 3:
                line[x] = (line[x] + (a + b) // 2) & 0xFF
            elif kind == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pred = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                line[x] = (line[x] + pred) & 0xFF
        rows.append(bytes(line))
        prev = line
    return width, height, rows


def bmp_entry(size):
    width, height, rows = read_png_rgba(PNG_DIR / f"mirax-icon-{size}.png")
    assert (width, height) == (size, size)
    # BITMAPINFOHEADER com altura dobrada (cor + máscara), linhas de baixo para cima.
    header = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    pixels = bytearray()
    for row in reversed(rows):
        for x in range(size):
            r, g, b, a = row[x * 4 : x * 4 + 4]
            pixels += bytes((b, g, r, a))
    mask_stride = ((size + 31) // 32) * 4
    mask = bytes(mask_stride * size)  # tudo 0: vale o canal alfa
    return header + bytes(pixels) + mask


def main():
    entries = [(s, bmp_entry(s)) for s in BMP_SIZES]
    entries += [(s, (PNG_DIR / f"mirax-icon-{s}.png").read_bytes()) for s in PNG_SIZES]
    out = bytearray(struct.pack("<HHH", 0, 1, len(entries)))
    offset = 6 + 16 * len(entries)
    for size, blob in entries:
        dim = 0 if size >= 256 else size
        out += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(blob), offset)
        offset += len(blob)
    for _, blob in entries:
        out += blob
    OUT.write_bytes(bytes(out))
    print(f"{OUT.relative_to(ROOT)}: {len(entries)} tamanhos, {len(out)} bytes")


if __name__ == "__main__":
    main()
