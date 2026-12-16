#!/usr/bin/env python3
"""Generate Kastro icon assets from the canonical geometry in resources/icon.svg.

Zero external dependencies (pure Python 3 stdlib: math, struct, zlib).
Outputs:
  - resources/AppIcon.ico   (multi-size 16..256 for Windows / build.rs)
  - resources/AppIcon.icns  (multi-size 16..1024 for macOS / bundle.sh)
  - docs/icon.png           (512x512 for README / web)

Usage:
  python scripts/make-icon.py
  python scripts/make-icon.py --preview <out_dir>
"""

import math
import struct
import sys
import zlib
from pathlib import Path

ICO_SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)
ICNS_TYPES = (
    (b"icp4", 16),
    (b"icp5", 32),
    (b"icp6", 64),
    (b"ic07", 128),
    (b"ic08", 256),
    (b"ic09", 512),
    (b"ic10", 1024),
    (b"ic11", 32),   # 16@2x
    (b"ic12", 64),   # 32@2x
    (b"ic13", 256),  # 128@2x
    (b"ic14", 512),  # 256@2x
)


def _clamp(v: float) -> int:
    return 0 if v < 0 else (255 if v > 255 else int(v + 0.5))


def _lerp_rgb(c0: tuple[int, int, int], c1: tuple[int, int, int], t: float) -> tuple[float, float, float]:
    t = 0.0 if t < 0.0 else (1.0 if t > 1.0 else t)
    return (
        c0[0] + (c1[0] - c0[0]) * t,
        c0[1] + (c1[1] - c0[1]) * t,
        c0[2] + (c1[2] - c0[2]) * t,
    )


def _sdf_rounded_box(px: float, py: float, cx: float, cy: float, hx: float, hy: float, r: float) -> float:
    qx = abs(px - cx) - (hx - r)
    qy = abs(py - cy) - (hy - r)
    dx = max(qx, 0.0)
    dy = max(qy, 0.0)
    return math.hypot(dx, dy) + min(max(qx, qy), 0.0) - r


def _point_in_quad(px: float, py: float, pts: tuple[tuple[float, float], ...]) -> bool:
    # Convex quad test (consistent winding)
    pos = neg = False
    for i in range(4):
        x1, y1 = pts[i]
        x2, y2 = pts[(i + 1) % 4]
        cross = (x2 - x1) * (py - y1) - (y2 - y1) * (px - x1)
        if cross > 0:
            pos = True
        elif cross < 0:
            neg = True
        if pos and neg:
            return False
    return True


def _sample_pixel(x: float, y: float) -> tuple[float, float, float, float]:
    """Evaluate RGBA (0..255) at coordinate (x, y) in 0..1024 space."""
    # Squircle background: x=80..944, y=80..944, rx=200, stroke=12
    d_bg = _sdf_rounded_box(x, y, 512.0, 512.0, 432.0, 432.0, 200.0)
    if d_bg > 6.0:
        return (0.0, 0.0, 0.0, 0.0)

    t_diag = ((x - 80.0) + (y - 80.0)) / (2.0 * 864.0)
    if d_bg > -6.0:
        r, g, b = (47.0, 56.0, 107.0)  # #2F386B border
    else:
        r, g, b = _lerp_rgb((20, 24, 46), (30, 36, 71), t_diag)  # #14182E -> #1E2447

    # Left vertical pillar of the K: x=272..400, y=256..768, rx=44
    d_pillar = _sdf_rounded_box(x, y, 336.0, 512.0, 64.0, 256.0, 44.0)
    if d_pillar <= 0.0:
        r, g, b = (244.0, 246.0, 255.0)  # #F4F6FF

    # Upper-right broadcast wing
    upper = ((432.0, 512.0), (636.0, 264.0), (764.0, 264.0), (560.0, 512.0))
    if _point_in_quad(x, y, upper):
        t_w = ((x - 432.0) + (y - 264.0)) / (332.0 + 248.0)
        r, g, b = _lerp_rgb((255, 90, 54), (255, 158, 44), t_w)

    # Lower-right broadcast wing
    lower = ((432.0, 512.0), (560.0, 512.0), (764.0, 760.0), (636.0, 760.0))
    if _point_in_quad(x, y, lower):
        t_w = ((x - 432.0) + (y - 512.0)) / (332.0 + 248.0)
        r, g, b = _lerp_rgb((255, 120, 48), (255, 184, 77), t_w)

    # Signal node at the apex: cx=728, cy=512, r=56
    if math.hypot(x - 728.0, y - 512.0) <= 56.0:
        r, g, b = (56.0, 226.0, 198.0)  # #38E2C6

    return (r, g, b, 255.0)


def render_rgba(size: int) -> bytes:
    """Render size x size RGBA image with supersampling."""
    ss = 4 if size <= 64 else (2 if size <= 256 else 1)
    scale = 1024.0 / size
    step = scale / ss
    inv_n = 1.0 / (ss * ss)
    out = bytearray(size * size * 4)
    idx = 0
    for py in range(size):
        y0 = py * scale
        for px in range(size):
            x0 = px * scale
            sr = sg = sb = sa = 0.0
            for sy in range(ss):
                yy = y0 + (sy + 0.5) * step
                for sx in range(ss):
                    xx = x0 + (sx + 0.5) * step
                    r, g, b, a = _sample_pixel(xx, yy)
                    # Premultiply for clean anti-aliasing
                    af = a / 255.0
                    sr += r * af
                    sg += g * af
                    sb += b * af
                    sa += a
            a_avg = sa * inv_n
            if a_avg > 0.5:
                af = a_avg / 255.0
                out[idx] = _clamp((sr * inv_n) / af)
                out[idx + 1] = _clamp((sg * inv_n) / af)
                out[idx + 2] = _clamp((sb * inv_n) / af)
                out[idx + 3] = _clamp(a_avg)
            idx += 4
    return bytes(out)


def encode_png(size: int, rgba: bytes) -> bytes:
    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    raw = bytearray()
    stride = size * 4
    for y in range(size):
        raw.append(0)
        raw.extend(rgba[y * stride : (y + 1) * stride])

    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def encode_ico_dib(size: int, rgba: bytes) -> bytes:
    """32-bit BGRA DIB + 1-bit AND mask for Windows ICO compatibility."""
    # BITMAPINFOHEADER (40 bytes): height is 2*size (XOR + AND masks)
    header = struct.pack("<IIIHHIIIIII", 40, size, size * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    xor_mask = bytearray(size * size * 4)
    # Bottom-up rows, BGRA order
    dst = 0
    for y in range(size - 1, -1, -1):
        row = y * size * 4
        for x in range(size):
            src = row + x * 4
            xor_mask[dst] = rgba[src + 2]
            xor_mask[dst + 1] = rgba[src + 1]
            xor_mask[dst + 2] = rgba[src]
            xor_mask[dst + 3] = rgba[src + 3]
            dst += 4
    # AND mask: 1 bit per pixel, padded to 4-byte boundary per row
    and_row_bytes = ((size + 31) // 32) * 4
    and_mask = bytes(and_row_bytes * size)
    return header + bytes(xor_mask) + and_mask


def write_ico(path: Path, cache: dict[int, tuple[bytes, bytes]]) -> None:
    entries = []
    payloads = []
    offset = 6 + 16 * len(ICO_SIZES)
    for size in ICO_SIZES:
        rgba, png = cache[size]
        data = encode_ico_dib(size, rgba) if size <= 48 else png
        w = 0 if size >= 256 else size
        h = 0 if size >= 256 else size
        entries.append(struct.pack("<BBBBHHII", w, h, 0, 0, 1, 32, len(data), offset))
        payloads.append(data)
        offset += len(data)
    header = struct.pack("<HHH", 0, 1, len(ICO_SIZES))
    path.write_bytes(header + b"".join(entries) + b"".join(payloads))


def write_icns(path: Path, cache: dict[int, tuple[bytes, bytes]]) -> None:
    chunks = []
    for tag, size in ICNS_TYPES:
        _, png = cache[size]
        chunks.append(tag + struct.pack(">I", len(png) + 8) + png)
    body = b"".join(chunks)
    path.write_bytes(b"icns" + struct.pack(">I", len(body) + 8) + body)


def main() -> None:
    root = Path(__file__).resolve().parent.parent
    needed_sizes = sorted(set(ICO_SIZES) | {s for _, s in ICNS_TYPES} | {512})
    cache: dict[int, tuple[bytes, bytes]] = {}
    for size in needed_sizes:
        rgba = render_rgba(size)
        cache[size] = (rgba, encode_png(size, rgba))

    if len(sys.argv) == 3 and sys.argv[1] == "--preview":
        out_dir = Path(sys.argv[2])
        out_dir.mkdir(parents=True, exist_ok=True)
        for s in (16, 32, 512):
            (out_dir / f"icon-{s}.png").write_bytes(cache[s][1])
        print(f"Previews written to {out_dir}")
        return

    ico = root / "resources" / "AppIcon.ico"
    icns = root / "resources" / "AppIcon.icns"
    docs_png = root / "docs" / "icon.png"

    write_ico(ico, cache)
    write_icns(icns, cache)
    docs_png.write_bytes(cache[512][1])

    print(f"Generated: {ico} ({ico.stat().st_size} bytes)")
    print(f"Generated: {icns} ({icns.stat().st_size} bytes)")
    print(f"Generated: {docs_png} ({docs_png.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
