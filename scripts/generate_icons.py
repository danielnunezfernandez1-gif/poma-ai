#!/usr/bin/env python3
"""Generate crisp Poma AI raster icons (PNG & Windows ICO) with zero external deps."""
import math
import os
import struct
import zlib


def write_png(path: str, width: int, height: int, rgba: bytes) -> None:
    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)
        raw.extend(rgba[y * stride : (y + 1) * stride])

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)


def sd_rounded_box(px: float, py: float, bx: float, by: float, r: float) -> float:
    qx = abs(px) - bx + r
    qy = abs(py) - by + r
    return math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - r


def sd_hexagon(px: float, py: float, r: float) -> float:
    # Pointy-top hexagon SDF
    kx, ky, kz = -0.866025404, 0.5, 0.577350269
    ax, ay = abs(py), abs(px)
    t = 2.0 * min(kx * ax + ky * ay, 0.0)
    ax -= t * kx
    ay -= t * ky
    ax -= max(-kz * r, min(kz * r, ax))
    ay -= r
    return math.hypot(ax, ay) * (1.0 if ay >= 0.0 else -1.0)


def blend(dst: tuple, src: tuple, alpha: float) -> tuple:
    a = max(0.0, min(1.0, alpha))
    return tuple(dst[i] * (1.0 - a) + src[i] * a for i in range(3)) + (max(dst[3], a * 255.0),)


def render_icon(size: int) -> bytes:
    out = bytearray(size * size * 4)
    bg = (8.0, 16.0, 13.0)
    bg_inner = (13.0, 26.0, 21.0)
    border = (21.0, 73.0, 53.0)
    forest = (15.0, 51.0, 37.0)
    emerald = (16.0, 185.0, 129.0)
    mint = (52.0, 211.0, 153.0)
    core = (238.0, 244.0, 241.0)

    aa = 1.6 / size
    for y in range(size):
        ny = (y + 0.5) / size * 2.0 - 1.0
        for x in range(size):
            nx = (x + 0.5) / size * 2.0 - 1.0
            d_box = sd_rounded_box(nx, ny, 0.96, 0.96, 0.42)
            mask = max(0.0, min(1.0, 0.5 - d_box / aa))
            if mask <= 0.0:
                continue

            # Subtle vertical tonal gradient inside obsidian badge
            t = (ny + 1.0) * 0.5
            col = (
                bg_inner[0] * (1.0 - t) + bg[0] * t,
                bg_inner[1] * (1.0 - t) + bg[1] * t,
                bg_inner[2] * (1.0 - t) + bg[2] * t,
                255.0,
            )

            # Outer subtle forest border ring
            d_border = abs(d_box + 0.05) - 0.018
            if d_border < aa:
                col = blend(col, border, 0.5 - d_border / aa)

            # Outer hexagon outline
            d_hex_out = sd_hexagon(nx, ny, 0.58)
            d_hex_ring = abs(d_hex_out) - 0.042
            if d_hex_ring < aa:
                col = blend(col, emerald, 0.5 - d_hex_ring / aa)

            # Inner filled hexagon
            d_hex_in = sd_hexagon(nx, ny, 0.36)
            if d_hex_in < aa:
                col = blend(col, forest, 0.5 - d_hex_in / aa)
            d_hex_in_ring = abs(d_hex_in) - 0.018
            if d_hex_in_ring < aa:
                col = blend(col, mint, 0.5 - d_hex_in_ring / aa)

            # Radial subtle glow behind core
            dist = math.hypot(nx, ny)
            if dist < 0.28:
                col = blend(col, emerald, (1.0 - dist / 0.28) * 0.28)

            # Central emerald circle + soft white core
            d_c1 = dist - 0.165
            if d_c1 < aa:
                col = blend(col, emerald, 0.5 - d_c1 / aa)
            d_c2 = dist - 0.068
            if d_c2 < aa:
                col = blend(col, core, 0.5 - d_c2 / aa)

            idx = (y * size + x) * 4
            out[idx] = int(max(0, min(255, round(col[0]))))
            out[idx + 1] = int(max(0, min(255, round(col[1]))))
            out[idx + 2] = int(max(0, min(255, round(col[2]))))
            out[idx + 3] = int(max(0, min(255, round(255.0 * mask))))
    return bytes(out)


def write_ico(path: str, png_entries: list[tuple[int, bytes]]) -> None:
    header = struct.pack("<HHH", 0, 1, len(png_entries))
    offset = 6 + 16 * len(png_entries)
    dirs = bytearray()
    payload = bytearray()
    for size, data in png_entries:
        w = 0 if size >= 256 else size
        h = 0 if size >= 256 else size
        dirs.extend(struct.pack("<BBBBHHII", w, h, 0, 0, 1, 32, len(data), offset))
        payload.extend(data)
        offset += len(data)
    with open(path, "wb") as f:
        f.write(header + bytes(dirs) + bytes(payload))


def main() -> None:
    base = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "src-tauri", "icons")
    os.makedirs(base, exist_ok=True)
    sizes = [16, 32, 48, 64, 128, 256]
    png_map = {}
    for s in sizes:
        rgba = render_icon(s)
        tmp_path = os.path.join(base, f"_{s}.png")
        write_png(tmp_path, s, s, rgba)
        with open(tmp_path, "rb") as f:
            png_map[s] = f.read()
        os.remove(tmp_path)

    with open(os.path.join(base, "32x32.png"), "wb") as f:
        f.write(png_map[32])
    with open(os.path.join(base, "128x128.png"), "wb") as f:
        f.write(png_map[128])
    with open(os.path.join(base, "128x128@2x.png"), "wb") as f:
        f.write(png_map[256])
    with open(os.path.join(base, "icon.png"), "wb") as f:
        f.write(png_map[256])

    write_ico(os.path.join(base, "icon.ico"), [(s, png_map[s]) for s in [16, 32, 48, 64, 128, 256]])
    print(f"Generated icons in {base}")


if __name__ == "__main__":
    main()
