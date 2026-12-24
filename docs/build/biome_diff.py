#!/usr/bin/env python3
"""Counts pixels that differ between two PNGs written by the ws-gen map example (8-bit RGB).
Use: python3 docs/build/biome_diff.py before/climate.png after/climate.png
climate.png paints every position with its biome tint, so 0 differing pixels = the same biome everywhere. See content-trees.md."""
import struct, sys, zlib

def read(path):
    d = open(path, "rb").read(); p = 8; w = h = 0; idat = b""
    while p < len(d):
        n, t = struct.unpack(">I4s", d[p:p + 8]); body = d[p + 8:p + 8 + n]; p += 12 + n
        if t == b"IHDR": w, h = struct.unpack(">II", body[:8])
        elif t == b"IDAT": idat += body
    raw = zlib.decompress(idat); bpp = 3; stride = w * bpp; out = bytearray(); prev = bytearray(stride); q = 0
    for _ in range(h):
        f = raw[q]; line = bytearray(raw[q + 1:q + 1 + stride]); q += 1 + stride
        for i in range(stride):
            a = line[i - bpp] if i >= bpp else 0; b = prev[i]; c = prev[i - bpp] if i >= bpp else 0
            if f == 1: line[i] = (line[i] + a) & 255
            elif f == 2: line[i] = (line[i] + b) & 255
            elif f == 3: line[i] = (line[i] + ((a + b) >> 1)) & 255
            elif f == 4:
                pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        out += line; prev = line
    return w, h, bytes(out)

if __name__ == "__main__":
    w, h, a = read(sys.argv[1]); _, _, b = read(sys.argv[2])
    n = sum(1 for i in range(0, len(a), 3) if a[i:i + 3] != b[i:i + 3])
    print(f"{n} of {w * h} pixels differ ({100 * n / (w * h):.2f}%)")
    sys.exit(1 if n else 0)
