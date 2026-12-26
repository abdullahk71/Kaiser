"""Draw Kaiser's icon (three level bars on a dark square) into the given folder."""
import struct, sys, zlib

BACKGROUND = (18, 20, 28, 255)
BARS = [(0.22, 0.52, (45, 212, 191, 255)),   # x, top, colour
        (0.42, 0.24, (250, 204, 21, 255)),
        (0.62, 0.40, (45, 212, 191, 255))]

def pixel(x, y):
    radius = 0.2
    dx = max(radius - x, x - (1 - radius), 0)
    dy = max(radius - y, y - (1 - radius), 0)
    if dx * dx + dy * dy > radius * radius:
        return (0, 0, 0, 0)
    for left, top, colour in BARS:
        if left <= x < left + 0.16 and top <= y < 0.78:
            return colour
    return BACKGROUND

def png(size):
    rows = b"".join(
        b"\x00" + bytes(c for i in range(size) for c in pixel((i + .5) / size, (j + .5) / size))
        for j in range(size))
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))

sizes = [32, 48, 256]
images = [png(s) for s in sizes]
out = struct.pack("<HHH", 0, 1, len(sizes))
offset = 6 + 16 * len(sizes)
for size, image in zip(sizes, images):
    out += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(image), offset)
    offset += len(image)
with open(sys.argv[1] + "/icon.ico", "wb") as f:
    f.write(out + b"".join(images))
with open(sys.argv[1] + "/icon.png", "wb") as f:
    f.write(images[-1])
