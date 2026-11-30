"""First replay: drive the Mikro MK3 LEDs and display from the host.

SAFETY: writes ONLY output reports 0x80 (LEDs) and 0xE0 (display) on the HID
interface (IF0): the same two reports NIHardwareService sends
(protocol.md 3.1, 3.2). Any other report ID is refused in code. No feature
writes, no 0xF3/0xF4, nothing to the DFU interface (IF1). These reports only
change what is lit/displayed right now. They do not touch flash.

Every report sent is logged with a timestamp to captures/replay/replay_<ts>.log.

Usage: .venv/Scripts/python tools/replay_out.py [--fast]
"""
import argparse
import datetime
import pathlib
import time

import hid

VID, PID = 0x17CC, 0x1700
ALLOWED = {0x80, 0xE0}
LOGDIR = pathlib.Path(__file__).resolve().parent.parent / "captures" / "replay"

# Button LED names, offset = input bit index + 1 (HYPOTHESIS being tested here)
BIT_NAMES = ["MASCHINE", "FAVORITES", "SEARCH", "VOLUME", "SWING", "TEMPO", "PLUGIN", "SAMPLE",
             "LEFT", "RIGHT", "PITCH", "MOD", "PERFORM", "NOTES", "GROUP", "AUTO",
             "LOCK", "NOTE REPEAT", "RESTART", "ERASE", "TAP", "FOLLOW", "PLAY", "REC",
             "STOP", "SHIFT", "FIXED VEL", "PAD MODE", "KEYBOARD", "CHORDS", "STEP", "SCENE",
             "PATTERN", "EVENTS", "VARIATION", "DUPLICATE", "SELECT", "SOLO", "MUTE"]

# 3x5 font, rows top->bottom
FONT = {
    "0": "111101101101111", "1": "010110010010111", "2": "111001111100111", "3": "111001111001111",
    "4": "101101111001001", "5": "111100111001111", "6": "111100111101111", "7": "111001001001001",
    "8": "111101111101111", "9": "111101111001111", "A": "010101111101101", "B": "110101110101110",
    "C": "011100100100011", "D": "110101101101110", "E": "111100110100111", "F": "111100110100100",
    "G": "011100101101011", "H": "101101111101101", "I": "111010010010111", "J": "001001001101010",
    "K": "101101110101101", "L": "100100100100111", "M": "101111111101101", "N": "110101101101101",
    "O": "010101101101010", "P": "110101110100100", "Q": "010101101110011", "R": "110101110101101",
    "S": "011100010001110", "T": "111010010010010", "U": "101101101101111", "V": "101101101101010",
    "W": "101101111111101", "X": "101101010101101", "Y": "101101010010010", "Z": "111001010100111",
    " ": "000000000000000", "-": "000000111000000", "=": "000111000111000", ":": "000010000010000",
    ".": "000000000000010", "/": "001001010100100", "+": "000010111010000",
}


class Mikro:
    def __init__(self, log):
        path = hid.enumerate(VID, PID)[0]["path"]
        self.d = hid.device()
        self.d.open_path(path)
        self.log = log
        self.t0 = time.perf_counter()

    def note(self, msg):
        line = f"{time.perf_counter() - self.t0:8.3f} # {msg}"
        print(line, flush=True)
        self.log.write(line + "\n")
        self.log.flush()

    def send(self, report: bytes):
        assert report[0] in ALLOWED, f"refusing report id 0x{report[0]:02X}"
        n = self.d.write(report)
        self.log.write(f"{time.perf_counter() - self.t0:8.3f} SEND len={len(report)} ret={n} "
                       f"{report.hex(' ')}\n")
        return n

    def leds(self, values):  # values: list of 80 ints (offsets 1..80)
        assert len(values) == 80 and all(0 <= v <= 127 for v in values)
        return self.send(bytes([0x80] + values))

    def frame(self, fb, lit_is_one):
        """fb: 32 rows x 128 cols of 0/1 (1 = lit). Two writes of 128 x 2 pages."""
        for y in (0, 2):
            data = bytearray()
            for pg in (y, y + 1):
                for c in range(128):
                    b = 0
                    for bit in range(8):
                        if fb[pg * 8 + bit][c]:
                            b |= 1 << bit
                    data.append(b if lit_is_one else b ^ 0xFF)
            hdr = bytes([0xE0]) + (0).to_bytes(2, "little") + y.to_bytes(2, "little") \
                + (128).to_bytes(2, "little") + (2).to_bytes(2, "little")
            self.send(hdr + bytes(data))
            time.sleep(0.02)

    def close(self):
        self.d.close()


def blank():
    return [[0] * 128 for _ in range(32)]


def text(fb, s, x, y, scale=2):
    for ch in s.upper():
        g = FONT.get(ch, FONT[" "])
        for r in range(5):
            for c in range(3):
                if g[r * 3 + c] == "1":
                    for dy in range(scale):
                        for dx in range(scale):
                            yy, xx = y + r * scale + dy, x + c * scale + dx
                            if 0 <= yy < 32 and 0 <= xx < 128:
                                fb[yy][xx] = 1
        x += 4 * scale
    return fb


def label(m, l1, l2="", lit_is_one=False):
    fb = blank()
    text(fb, l1, 1, 2)
    text(fb, l2, 1, 18)
    m.frame(fb, lit_is_one)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--fast", action="store_true")
    a = ap.parse_args()
    k = 0.4 if a.fast else 1.0
    LOGDIR.mkdir(parents=True, exist_ok=True)
    ts = datetime.datetime.now().strftime("%Y%m%d_%H%M%S")
    with open(LOGDIR / f"replay_{ts}.log", "w") as log:
        m = Mikro(log)
        # Polarity guess for labels: NI clears with FF and FF is the majority
        # background, so guess lit = bit 0.
        LIT1 = False
        off = [0] * 80
        try:
            m.note("S0 LEDs all 0, display all bytes 0x00")
            m.leds(off)
            fb = blank()
            m.frame(fb, lit_is_one=True)          # all 0x00
            time.sleep(4 * k)

            m.note("S1 display all bytes 0xFF")
            m.frame(fb, lit_is_one=False)         # all 0xFF
            time.sleep(4 * k)

            m.note("S2 polarity: top drawn with 1=lit, bottom drawn with 0=lit")
            top, bot = text(blank(), "TOP 1=LIT", 1, 2), text(blank(), "BOT 0=LIT", 1, 18)
            for y in (0, 2):
                src, l1 = (top, True) if y == 0 else (bot, False)
                data = bytearray()
                for pg in (y, y + 1):
                    for c in range(128):
                        b = sum((src[pg * 8 + bit][c] & 1) << bit for bit in range(8))
                        data.append(b if l1 else b ^ 0xFF)
                m.send(bytes([0xE0, 0, 0, y, 0, 128, 0, 2, 0]) + bytes(data))
                time.sleep(0.02)
            time.sleep(7 * k)

            m.note("S3 all 39 button LEDs = 127")
            label(m, "S3 BUTTONS", "ALL = 127", LIT1)
            m.leds([127] * 39 + [0] * 41)
            time.sleep(5 * k)

            m.note("S4 pad grid: rows 1-4 = 4..7, 5-8 = 8..11, 9-12 = 16..19, 13-16 = 124..127")
            label(m, "S4 PADS", "ROW=COLOR COL=LVL", LIT1)
            vals = [0] * 80
            grid = {1: 4, 2: 5, 3: 6, 4: 7, 5: 8, 6: 9, 7: 10, 8: 11,
                    9: 16, 10: 17, 11: 18, 12: 19, 13: 124, 14: 125, 15: 126, 16: 127}
            for pad, v in grid.items():
                row, col = divmod(pad - 1, 4)
                idx = (3 - row) * 4 + col
                vals[40 + idx - 1] = v          # offset 40+idx -> list index 39+idx
            m.leds(vals)
            time.sleep(8 * k)

            m.note("S5 strip chase offsets 56..80, value 127")
            label(m, "S5 STRIP", "CHASE 56-80", LIT1)
            for o in range(56, 81):
                v = [0] * 80
                v[o - 1] = 127
                m.leds(v)
                time.sleep(0.2 * k)
            time.sleep(1 * k)

            m.note("S6 button chase, offsets 1..39, value 127, expected name on display")
            for o in range(1, 40):
                v = [0] * 80
                v[o - 1] = 127
                m.leds(v)
                label(m, f"LED {o:02d}", BIT_NAMES[o - 1], LIT1)
                m.note(f"S6 LED {o:02d} expect {BIT_NAMES[o - 1]}")
                time.sleep(0.8 * k)

            m.note("S7 done: LEDs off, label")
            m.leds(off)
            label(m, "REPLAY DONE", "HELLO MIKRO", LIT1)
        finally:
            m.close()


if __name__ == "__main__":
    main()
