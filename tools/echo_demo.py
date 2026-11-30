"""Echo demo: input drives the Mikro's own LEDs and display. Self-verifying map.

- Press a button: the LED at offset (bit index + 1) lights and the decoded name
  shows on the display. If the wrong button lights up, the map is wrong.
- Press a pad: LED 40+idx shows brightness by pressure (value 124..127, which
  tests the "colour<<2 | brightness" HYPOTHESIS).
- Touch strip: one of LEDs 56..80 follows the finger.
- Encoder: position and running count on the display.

Timing model (measured 2026-11-30, protocol.md 3.3): the device accepts an
LED write about every 12-16 ms and a display write about every 37-40 ms,
regardless of size, and writes block until accepted. So:
  - the input thread only decodes and updates the "desired state" (never blocks on output)
  - one writer thread sends the LATEST state only (coalescing), LEDs first,
    then at most one changed display line (one 40 ms write) before checking LEDs again.

Writes only 0x80 / 0xE0 (enforced by replay_out.Mikro.send).
Runs --minutes (default 15) or until captures/replay/STOP exists.

Usage: .venv/Scripts/python tools/echo_demo.py [--minutes 15] [--lit-one]
"""
import argparse
import datetime
import pathlib
import sys
import threading
import time

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from decode_input import BUTTONS, decode_01, decode_02, pad_number  # noqa: E402
from replay_out import LOGDIR, Mikro, blank, text  # noqa: E402


class State:
    def __init__(self):
        self.lock = threading.Lock()
        self.dirty = threading.Event()
        self.leds = [0] * 80
        self.lines = ["ECHO DEMO V2", "PRESS ANYTHING"]

    def set_led(self, i, v):
        with self.lock:
            if self.leds[i] != v:
                self.leds[i] = v
                self.dirty.set()

    def set_lines(self, l1, l2):
        with self.lock:
            if self.lines != [l1, l2]:
                self.lines = [l1, l2]
                self.dirty.set()


def line_write(m, text_line, page_y, lit_is_one):
    """Render one text line into pages page_y..page_y+1 and send a single 0xE0."""
    fb = blank()
    text(fb, text_line[:16], 1, 2)
    data = bytearray()
    for pg in (0, 1):
        for c in range(128):
            b = sum((fb[pg * 8 + bit][c] & 1) << bit for bit in range(8))
            data.append(b if lit_is_one else b ^ 0xFF)
    m.send(bytes([0xE0, 0, 0, page_y, 0, 128, 0, 2, 0]) + bytes(data))


def writer(m, st, stop, lit_is_one, stats):
    sent_leds, sent_lines = None, [None, None]
    while not stop.is_set():
        st.dirty.wait(0.1)
        st.dirty.clear()
        while True:
            with st.lock:
                leds, lines = list(st.leds), list(st.lines)
            if leds != sent_leds:
                t = time.perf_counter()
                m.leds(leds)
                stats["led"].append(time.perf_counter() - t)
                sent_leds = leds
                continue                     # re-check LEDs before any display write
            changed = [i for i in (0, 1) if lines[i] != sent_lines[i]]
            if not changed:
                break
            i = changed[0]                   # one display line per pass, then LEDs again
            t = time.perf_counter()
            line_write(m, lines[i], 0 if i == 0 else 2, lit_is_one)
            stats["disp"].append(time.perf_counter() - t)
            sent_lines[i] = lines[i]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--minutes", type=float, default=15)
    ap.add_argument("--lit-one", action="store_true", help="draw with bit 1 = lit (default bit 0 = lit)")
    a = ap.parse_args()
    LOGDIR.mkdir(parents=True, exist_ok=True)
    stopf = LOGDIR / "STOP"
    stopf.unlink(missing_ok=True)
    ts = datetime.datetime.now().strftime("%Y%m%d_%H%M%S")
    with open(LOGDIR / f"echo_{ts}.log", "w") as log:
        m = Mikro(log)
        st, stop = State(), threading.Event()
        stats = {"led": [], "disp": []}
        wt = threading.Thread(target=writer, args=(m, st, stop, a.lit_one, stats), daemon=True)
        wt.start()
        st.dirty.set()
        prev_buttons, prev_enc, enc_count = 0, None, 0
        t_end = time.time() + a.minutes * 60
        m.note("echo demo v2 start")
        try:
            while time.time() < t_end and not stopf.exists():
                r = m.d.read(64, 50)          # input thread: decode only, never write
                if not r:
                    continue
                r = bytes(r)
                if r[0] == 0x01 and len(r) >= 14:
                    d = decode_01(r)
                    ch = d["buttons"] ^ prev_buttons
                    for n in range(48):
                        if ch >> n & 1:
                            down = d["buttons"] >> n & 1
                            name = BUTTONS.get(f"b{1 + n // 8}.{n % 8}", f"BIT {n}")
                            if n < 39:
                                st.set_led(n, 127 if down else 0)
                            if down:
                                st.set_lines(name.replace("_", " "),
                                             f"BIT {n} LED {n + 1}" if n < 39 else f"BIT {n} NO LED")
                            m.note(f"btn bit {n} {name} {'down' if down else 'up'}")
                    prev_buttons = d["buttons"]
                    if prev_enc is not None and d["enc"] != prev_enc:
                        enc_count += ((d["enc"] - prev_enc + 8) % 16) - 8
                        st.set_lines(f"ENCODER {d['enc']:2d}", f"COUNT {enc_count:+d}")
                    prev_enc = d["enc"]
                    strip = d["u1"]
                    target = 56 + round((strip - 1) * 24 / 199) if strip else None
                    for o in range(56, 81):
                        st.set_led(o - 1, 127 if o == target else 0)
                    if strip:
                        st.set_lines("STRIP", f"POS {strip}")
                elif r[0] == 0x02:
                    for idx, _flag, v in decode_02(r):
                        if idx > 15:
                            continue
                        lvl = 0 if v < 200 else 124 + min(3, v * 4 // 4096)
                        st.set_led(39 + idx, lvl)
                        if v >= 200:
                            st.set_lines(f"PAD {pad_number(idx)}", f"LED LEVEL {lvl}")
        finally:
            stop.set()
            wt.join(1)
            m.leds([0] * 80)
            for k, v in stats.items():
                if v:
                    v.sort()
                    m.note(f"{k} writes n={len(v)} median={v[len(v) // 2] * 1000:.1f}ms max={v[-1] * 1000:.1f}ms")
            m.note("echo demo end")
            m.close()


if __name__ == "__main__":
    main()
