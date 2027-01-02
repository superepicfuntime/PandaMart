"""Small PNG reader/writer shared by catalog tooling (standard library only)."""

import struct
import zlib


def paeth(a, b, c):
    p = a + b - c
    return (a, b, c)[min(range(3), key=lambda i: abs(p - (a, b, c)[i]))]


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xffffffff)


def read_png(data, max_size=8192):
    if not data.startswith(b"\x89PNG\r\n\x1a\n"):
        raise ValueError("not a PNG")
    header = None
    compressed = bytearray()
    at = 8
    ended = False
    while at + 12 <= len(data):
        size = struct.unpack_from(">I", data, at)[0]
        kind = data[at + 4:at + 8]
        end = at + 8 + size
        if end + 4 > len(data):
            raise ValueError("truncated PNG chunk")
        part = data[at + 8:end]
        crc = struct.unpack_from(">I", data, end)[0]
        if zlib.crc32(kind + part) & 0xffffffff != crc:
            raise ValueError(f"invalid {kind.decode('ascii', errors='replace')} checksum")
        if kind == b"IHDR":
            if header is not None or size != 13:
                raise ValueError("invalid PNG header")
            header = struct.unpack(">IIBBBBB", part)
        elif kind == b"IDAT":
            compressed.extend(part)
        elif kind == b"IEND":
            ended = True
            break
        at = end + 4
    if not ended or header is None or not compressed:
        raise ValueError("missing PNG header, data or end")
    width, height, depth, color, compression, filter_method, interlace = header
    if not (0 < width <= max_size and 0 < height <= max_size):
        raise ValueError(f"{width}x{height} exceeds 1..{max_size}")
    if depth != 8 or color not in (0, 2, 4, 6) or compression != 0 or filter_method != 0 or interlace != 0:
        raise ValueError("expected noninterlaced 8-bit grayscale, RGB, grayscale-alpha or RGBA PNG")
    channels = {0: 1, 2: 3, 4: 2, 6: 4}[color]
    stride = width * channels
    decoder = zlib.decompressobj()
    expected = (stride + 1) * height
    try:
        raw = decoder.decompress(compressed, expected + 1)
    except zlib.error as why:
        raise ValueError("invalid PNG image data") from why
    if len(raw) != expected or not decoder.eof or decoder.unused_data:
        raise ValueError("invalid PNG image data length")
    previous = bytearray(stride)
    rgba = bytearray(width * height * 4)
    for y in range(height):
        start = y * (stride + 1)
        filter_type = raw[start]
        if filter_type > 4:
            raise ValueError(f"unknown PNG filter {filter_type}")
        row = bytearray(raw[start + 1:start + 1 + stride])
        for x in range(stride):
            a = row[x - channels] if x >= channels else 0
            b = previous[x]
            c = previous[x - channels] if x >= channels else 0
            add = (0, a, b, (a + b) // 2, paeth(a, b, c))[filter_type]
            row[x] = (row[x] + add) & 255
        for x in range(width):
            i = x * channels
            out = (y * width + x) * 4
            if color == 0:
                rgba[out:out + 4] = bytes((row[i], row[i], row[i], 255))
            elif color == 2:
                rgba[out:out + 4] = bytes((row[i], row[i + 1], row[i + 2], 255))
            elif color == 4:
                rgba[out:out + 4] = bytes((row[i], row[i], row[i], row[i + 1]))
            else:
                rgba[out:out + 4] = row[i:i + 4]
        previous = row
    return width, height, color, rgba


def write_png(width, height, rgba):
    if width < 1 or height < 1 or len(rgba) != width * height * 4:
        raise ValueError("invalid RGBA image dimensions")
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        raw.extend(rgba[y * width * 4:(y + 1) * width * 4])
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
