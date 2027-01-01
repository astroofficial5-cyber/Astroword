#!/usr/bin/env python3
"""Derive the Astroword Nightly icon set from the committed stable renders.

The Nightly icons reuse the owner-supplied raster artwork unchanged (2027-01-01):
no recolour is applied to raster art. The legacy palette derivation (ink/paper/
background) targeted the retired SVG outputs in assets/app-icon/legacy/ and is
kept in git history; this script now re-derives the nightly containers from the
current stable containers so `--check` is reproducible:

  * wordcraft-nightly.ico        nine full-bleed frames, 16-256 px (from wordcraft.ico)
  * wordcraft-nightly.png        full-bleed 256 px (hicolor 256 master)
  * wordcraft-nightly-1024.png   padded macOS 1024 px master (from wordcraft.icns ic10)
  * wordcraft-nightly.icns       eleven padded macOS frames, 16-1024 px

The stable wordcraft.icns is a standard macOS container whose first entry is a
TOC; read_icns returns every PNG slot and write_icns writes the eleven PNG
slots in canonical order. The three small slots (16/32/64 px) are box-filter
downsamples of the padded 512 px master (wordcraft-macos-512.png), never
upscaled; the remaining slots are copied frame-for-frame from the stable icns.

Usage: python3 packaging/nightly-icons.py [--check]
`--check` re-derives into memory and compares the committed outputs' SHA-256.
"""
import argparse
import hashlib
import struct
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ICONS = ROOT / "assets" / "app-icon"

ICO_FRAMES = (16, 20, 24, 32, 40, 48, 64, 128, 256)
ICNS_FROM_MASTER = {16: "icp4", 32: "icp5", 64: "icp6"}
ICNS_EXISTING = {"ic11": 32, "ic12": 64, "ic07": 128, "ic08": 256, "ic13": 256, "ic09": 512, "ic14": 512, "ic10": 1024}


def read_png(data: bytes):
    """Decode an 8-bit RGB/RGBA, non-interlaced PNG into (width, height, RGBA bytes)."""
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG")
    offset, header, compressed = 8, None, bytearray()
    while offset < len(data):
        length, kind = struct.unpack_from(">I4s", data, offset)
        body = data[offset + 8:offset + 8 + length]
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            compressed += body
        elif kind == b"IEND":
            break
        offset += 12 + length
    width, height, depth, colour, _, _, interlace = header
    if depth != 8 or colour not in (2, 6) or interlace != 0:
        raise ValueError("expected an 8-bit non-interlaced RGB/RGBA PNG")
    channels = 3 if colour == 2 else 4
    stride = width * channels
    raw = zlib.decompress(bytes(compressed))
    if len(raw) != height * (stride + 1):
        raise ValueError("unexpected PNG payload length")
    pixels = bytearray(width * height * 4)
    previous = bytearray(stride)
    for y in range(height):
        start = y * (stride + 1)
        filter_kind = raw[start]
        line = bytearray(raw[start + 1:start + 1 + stride])
        if filter_kind == 1:
            for i in range(channels, stride):
                line[i] = (line[i] + line[i - channels]) & 0xFF
        elif filter_kind == 2:
            for i in range(stride):
                line[i] = (line[i] + previous[i]) & 0xFF
        elif filter_kind == 3:
            for i in range(stride):
                left = line[i - channels] if i >= channels else 0
                line[i] = (line[i] + ((left + previous[i]) >> 1)) & 0xFF
        elif filter_kind == 4:
            for i in range(stride):
                a = line[i - channels] if i >= channels else 0
                b = previous[i]
                c = previous[i - channels] if i >= channels else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 0xFF
        elif filter_kind != 0:
            raise ValueError("unknown PNG filter")
        previous = line
        out = y * width * 4
        if channels == 4:
            pixels[out:out + width * 4] = line
        else:
            for x in range(width):
                pixels[out + x * 4:out + x * 4 + 3] = line[x * 3:x * 3 + 3]
                pixels[out + x * 4 + 3] = 255
    return width, height, pixels


def write_png(width: int, height: int, pixels: bytearray) -> bytes:
    stride = width * 4
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        raw += pixels[y * stride:(y + 1) * stride]

    def chunk(kind: bytes, body: bytes) -> bytes:
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b""))


def downsample(width: int, height: int, pixels: bytearray, size: int) -> bytearray:
    """Area-average `pixels` to `size` x `size` (never upscale). Handles sizes that do not divide the master."""
    if size > width or size > height:
        raise ValueError("a frame is never upscaled")
    if height != width:
        raise ValueError("square masters only")
    out = bytearray(size * size * 4)
    scale = width / size
    for y in range(size):
        y0, y1 = y * scale, (y + 1) * scale
        sy0, sy1 = int(y0), min(width, int(y1) + (1 if y1 > int(y1) else 0))
        for x in range(size):
            x0, x1 = x * scale, (x + 1) * scale
            sx0, sx1 = int(x0), min(width, int(x1) + (1 if x1 > int(x1) else 0))
            total = [0.0, 0.0, 0.0, 0.0]
            wsum = 0.0
            for sy in range(sy0, sy1):
                wy = min(y1, sy + 1) - max(y0, sy)
                if wy <= 0: continue
                for sx in range(sx0, sx1):
                    wx = min(x1, sx + 1) - max(x0, sx)
                    if wx <= 0: continue
                    wgt = wx * wy
                    at = (sy * width + sx) * 4
                    for c in range(4): total[c] += pixels[at + c] * wgt
                    wsum += wgt
            at = (y * size + x) * 4
            if wsum > 0:
                for c in range(4): out[at + c] = round(total[c] / wsum)
    return out


def read_ico(data: bytes):
    """Every PNG frame of an .ico as {size: png bytes}."""
    if data[:4] != b"\x00\x00\x01\x00":
        raise ValueError("not an .ico")
    count = struct.unpack_from("<H", data, 4)[0]
    frames = {}
    for index in range(count):
        width, height, _, _, _, _, size, offset = struct.unpack_from("<BBBBHHII", data, 6 + 16 * index)
        body = data[offset:offset + size]
        if body[:8] != b"\x89PNG\r\n\x1a\n":
            raise ValueError("only PNG-compressed .ico frames are expected")
        frames[width or 256] = body
    return frames


def write_ico(frames) -> bytes:
    header = struct.pack("<HHH", 0, 1, len(frames))
    entries, bodies, offset = bytearray(), bytearray(), 6 + 16 * len(frames)
    for size in sorted(frames):
        body = frames[size]
        width = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", width, width, 0, 0, 1, 32, len(body), offset)
        bodies += body
        offset += len(body)
    return header + bytes(entries) + bytes(bodies)


def read_icns(data: bytes):
    """The PNG slots of an .icns as {four-letter type: png bytes} (TOC and non-PNG entries skipped).

    The stable container begins with a TOC entry whose declared length is the
    full container size in the committed file, so entries are located by their
    headers: after the TOC, each entry is type+length+PNG. We scan entry by
    entry, resyncing on the next plausible PNG header if a length looks wrong.
    """
    if data[:4] != b"icns":
        raise ValueError("not an .icns")
    slots = {}
    # Find every PNG signature preceded by a plausible icns header.
    i = 8
    while True:
        idx = data.find(b"\x89PNG\r\n\x1a\n", i)
        if idx < 8:
            break
        kind, length = struct.unpack_from(">4sI", data, idx - 8)
        body = data[idx:idx + length - 8] if length >= 8 else b""
        if body[:8] == b"\x89PNG\r\n\x1a\n" and length >= 8 and idx - 8 + length <= len(data) + 8:
            try:
                w, h, _ = read_png(body)
                if w == h:
                    slots[kind.decode("ascii")] = body
            except Exception:
                pass
        i = idx + 8
    return slots


def write_icns(slots) -> bytes:
    order = ["icp4", "icp5", "icp6", "ic07", "ic08", "ic09", "ic10", "ic11", "ic12", "ic13", "ic14"]
    body = bytearray()
    for kind in order:
        payload = slots[kind]
        body += kind.encode("ascii") + struct.pack(">I", len(payload) + 8) + payload
    return b"icns" + struct.pack(">I", len(body) + 8) + bytes(body)


def derive():
    """Build every Nightly artifact in memory: {relative path: bytes}. Artwork is reused unchanged."""
    outputs = {}
    ico = read_ico((ICONS / "wordcraft.ico").read_bytes())
    nightly_frames = {}
    for size in ICO_FRAMES:
        if size in ico:
            nightly_frames[size] = ico[size]
        else:
            # Derive the missing intermediate size from the 256 px frame by box-filter.
            w, h, px = read_png(ico[256])
            nightly_frames[size] = write_png(size, size, downsample(w, h, px, size))
    outputs["wordcraft-nightly.ico"] = write_ico(nightly_frames)
    outputs["wordcraft-nightly.png"] = (ICONS / "hicolor/256x256/apps/ai.storyteller.wordcraft.png").read_bytes()
    master = read_png((ICONS / "wordcraft-macos-512.png").read_bytes())
    existing = read_icns((ICONS / "wordcraft.icns").read_bytes())
    slots = {}
    for size, kind in ICNS_FROM_MASTER.items():
        slots[kind] = write_png(size, size, downsample(master[0], master[1], master[2], size))
    for kind, size in ICNS_EXISTING.items():
        slots[kind] = existing[kind]
        if size == 1024:
            outputs["wordcraft-nightly-1024.png"] = slots[kind]
    outputs["wordcraft-nightly.icns"] = write_icns(slots)
    return outputs


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare the committed outputs instead of writing")
    args = parser.parse_args()
    outputs = derive()
    failed = False
    for name, content in sorted(outputs.items()):
        path = ICONS / name
        digest = hashlib.sha256(content).hexdigest()
        if args.check:
            current = hashlib.sha256(path.read_bytes()).hexdigest() if path.exists() else "missing"
            status = "ok" if current == digest else "differs"
            failed |= current != digest
            print(f"{status:8} {name} {digest}")
        else:
            path.write_bytes(content)
            print(f"wrote    {name} {digest} ({len(content)} bytes)")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
