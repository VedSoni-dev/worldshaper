#!/usr/bin/env python3
"""Pack PNG files into one Windows .ico (PNG-compressed entries, which Windows Vista and later read at every size).
Usage: windows-ico.py out.ico 16.png 32.png 48.png ... (largest 256)"""
import struct, sys

def size_of(png):
    if png[:8] != b"\x89PNG\r\n\x1a\n" or png[12:16] != b"IHDR":
        raise SystemExit("not a PNG")
    return struct.unpack(">II", png[16:24])

out, files = sys.argv[1], sys.argv[2:]
images = []
for f in files:
    data = open(f, "rb").read()
    w, h = size_of(data)
    if w != h or w > 256:
        raise SystemExit(f"{f}: icons must be square and at most 256 px, got {w}x{h}")
    images.append((w, data))
images.sort(key=lambda i: i[0])
head = struct.pack("<HHH", 0, 1, len(images))
offset = 6 + 16 * len(images)
table = b""
for w, data in images:
    table += struct.pack("<BBBBHHII", w % 256, w % 256, 0, 0, 1, 32, len(data), offset)
    offset += len(data)
open(out, "wb").write(head + table + b"".join(d for _, d in images))
