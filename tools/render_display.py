"""Rebuild the Mikro MK3 128x32 display from 0xE0 writes in a USBPcap capture.

Applies every host->device 0xE0 report in order to a framebuffer and saves PNG
snapshots. Packing is a HYPOTHESIS. Pick one with --mode:
  page : header (x px, y page, w px, h pages); data = for page: for col: 1 byte,
         bit0 = top pixel of the 8-row page (SSD1306-style)          [default]
  row  : data = for row in h*8: for byte in ceil(w/8): 8 horizontal pixels, MSB left
--invert flips bit meaning (default: bit 1 = lit = white in the PNG).

Output PNGs go to derived/display/ (never captures/). Scaled x4.

Usage: python tools/render_display.py <capture.pcapng> [--mode page|row] [--invert] [--every N]
"""
import argparse
import pathlib
import struct
import sys
import zlib

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from pcap_events import parse_usbpcap, read_packets  # noqa: E402

W, H = 128, 32
OUT = pathlib.Path(__file__).resolve().parent.parent / "derived" / "display"


def write_png(path, fb, scale=4, invert=False):
    rows = []
    for y in range(H * scale):
        row = bytearray([0])
        for x in range(W * scale):
            v = fb[y // scale][x // scale] ^ invert
            row.append(255 if v else 0)
        rows.append(bytes(row))
    raw = b"".join(rows)

    def chunk(t, d):
        c = struct.pack(">I", len(d)) + t + d
        return c + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    png = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", W * scale, H * scale, 8, 0, 0, 0, 0))
           + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))
    path.write_bytes(png)


def apply(fb, d, mode):
    x, y, w, h = struct.unpack_from("<HHHH", d, 1)
    data = d[9:]
    if mode == "page":
        i = 0
        for pg in range(h):
            for c in range(w):
                if i >= len(data):
                    return x, y, w, h
                b = data[i]
                i += 1
                for bit in range(8):
                    yy, xx = (y + pg) * 8 + bit, x + c
                    if yy < H and xx < W:
                        fb[yy][xx] = b >> bit & 1
    else:
        bpr = (w + 7) // 8
        for r in range(h * 8):
            for bx in range(bpr):
                i = r * bpr + bx
                if i >= len(data):
                    return x, y, w, h
                b = data[i]
                for bit in range(8):
                    yy, xx = y * 8 + r, x + bx * 8 + bit
                    if yy < H and xx < W and bx * 8 + bit < w:
                        fb[yy][xx] = b >> (7 - bit) & 1
    return x, y, w, h


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("capture")
    ap.add_argument("--mode", default="page", choices=["page", "row"])
    ap.add_argument("--invert", action="store_true")
    ap.add_argument("--every", type=int, default=1, help="save a PNG every N writes")
    a = ap.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    stem = pathlib.Path(a.capture).stem.removesuffix(".mikro")
    fb = [[0] * W for _ in range(H)]
    n, t0 = 0, None
    for t, raw in read_packets(a.capture):
        t0 = t0 or t
        p = parse_usbpcap(raw)
        d = p["data"]
        if p["xfer"] == 1 and not p["completion"] and p["ep"] == 0x01 and d[:1] == b"\xe0":
            x, y, w, h = apply(fb, d, a.mode)
            n += 1
            if n % a.every == 0:
                fn = OUT / f"{stem}_{a.mode}{'_inv' if a.invert else ''}_{n:03d}_t{t - t0:07.3f}.png"
                write_png(fn, fb, invert=a.invert)
                print(f"{fn.name}  write x={x} y={y} w={w} h={h}")
    print(f"{n} writes")


if __name__ == "__main__":
    main()
