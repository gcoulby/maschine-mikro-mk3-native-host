"""Guided input capture over hidapi. Read-only: never writes to the device.

Walks through a list of single actions. For each one it records all input
reports while you perform the action, then saves one log per action to
captures/hidlogs/<action>_<ts>.log (format: "t_ms id hex", every report,
no dedup, so timing and repeat rates are preserved).

Run it in your own terminal (it is interactive):
  .venv/Scripts/python tools/capture_actions.py            # full list
  .venv/Scripts/python tools/capture_actions.py pad01 enc  # only actions whose name contains any of these

At each prompt: press Enter to start recording, do the action, press Enter to
stop. Type 's' + Enter to skip an action, 'q' + Enter to quit.
"""
import datetime
import pathlib
import sys
import threading
import time

import hid

VID, PID = 0x17CC, 0x1700
OUT = pathlib.Path(__file__).resolve().parent.parent / "captures" / "hidlogs"

ACTIONS = [
    ("idle_10s", "Touch nothing. Wait ~10 s."),
    ("pad01_press_soft", "Press pad 1 (bottom-left) once, softly, and release."),
    ("pad01_press_hard", "Press pad 1 once, hard, and release."),
    ("pad01_hold_aftertouch", "Press pad 1, hold, vary pressure for ~3 s, release."),
    ("pad16_press_soft", "Press pad 16 (top-right) once, softly, and release."),
    ("pads_1_to_16_in_order", "Tap each pad once, 1 to 16 (bottom-left, row by row upward)."),
    ("pads_two_at_once", "Press pad 1 and pad 16 together, release together."),
    ("encoder_turn_cw_3", "Turn the encoder clockwise exactly 3 detents."),
    ("encoder_turn_ccw_3", "Turn the encoder counter-clockwise exactly 3 detents."),
    ("encoder_press", "Press the encoder down once and release."),
    ("encoder_touch", "Touch the encoder top without turning or pressing, then let go."),
    ("touchstrip_tap_left", "Tap the far left of the touch strip once."),
    ("touchstrip_tap_right", "Tap the far right of the touch strip once."),
    ("touchstrip_slide_l2r", "Slide one finger slowly left to right along the strip."),
    ("touchstrip_two_fingers", "Put two fingers on the strip at once, then lift."),
    ("buttons_each_in_order", "Press and release every button once, left-to-right, top-to-bottom. "
                              "Say the order out loud / note it - we'll map bits from this."),
    ("shift_hold", "Hold SHIFT for ~2 s, release."),
]


def hx(b):
    return " ".join(f"{x:02x}" for x in b)


class Recorder:
    def __init__(self, dev):
        self.dev = dev
        self.buf = None
        self.t0 = 0.0
        self.stop = False
        self.lock = threading.Lock()
        threading.Thread(target=self._run, daemon=True).start()

    def _run(self):
        while not self.stop:
            r = self.dev.read(64, 50)  # 50 ms timeout
            if r:
                with self.lock:
                    if self.buf is not None:
                        self.buf.append((time.perf_counter() - self.t0, bytes(r)))

    def start(self):
        with self.lock:
            self.t0 = time.perf_counter()
            self.buf = []

    def finish(self):
        with self.lock:
            b, self.buf = self.buf, None
        return b


def main():
    filt = sys.argv[1:]
    actions = [a for a in ACTIONS if not filt or any(f in a[0] for f in filt)]
    OUT.mkdir(parents=True, exist_ok=True)
    devs = hid.enumerate(VID, PID)
    if not devs:
        sys.exit("Mikro MK3 HID interface not found. Is it plugged in?")
    dev = hid.device()
    dev.open_path(devs[0]["path"])
    rec = Recorder(dev)
    print(f"Recording to {OUT}\n")
    for name, instr in actions:
        print(f"== {name}\n   {instr}")
        a = input("   Enter = start, s = skip, q = quit > ").strip().lower()
        if a == "q":
            break
        if a == "s":
            continue
        rec.start()
        input("   recording... Enter = stop > ")
        reports = rec.finish()
        ts = datetime.datetime.now().strftime("%Y%m%d_%H%M%S")
        fn = OUT / f"{name}_{ts}.log"
        lines = [f"# {name} {ts}", f"# action: {instr}"]
        lines += [f"{t * 1000:9.1f} {r[0]:02x} {hx(r)}" for t, r in reports]
        fn.write_text("\n".join(lines) + "\n")
        ids = {}
        for _, r in reports:
            ids[r[0]] = ids.get(r[0], 0) + 1
        print(f"   saved {len(reports)} reports {dict((f'0x{k:02X}', v) for k, v in ids.items())} -> {fn.name}\n")
    rec.stop = True
    time.sleep(0.1)
    dev.close()


if __name__ == "__main__":
    main()
