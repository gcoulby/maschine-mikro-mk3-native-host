"""Passive reads from the Mikro MK3 HID interface. Never writes.

- GET_FEATURE on the feature report IDs declared in the HID caps.
- Listens to input reports for N seconds and logs them, deduplicating
  identical consecutive reports per report ID.

Raw log goes to captures/hidlogs/<label>_<ts>.log (one line per report,
"t_ms id hex"). Raw logs are evidence: never edit them.

Usage: .venv/Scripts/python tools/read_passive.py [seconds] [label] [--no-feature]
"""
import datetime
import pathlib
import sys
import time

import hid

VID, PID = 0x17CC, 0x1700
FEATURE_IDS = {0xD0: 33, 0xD8: 33, 0xD9: 33, 0xF8: 33}  # max feature len from caps
OUT = pathlib.Path(__file__).resolve().parent.parent / "captures" / "hidlogs"


def hx(b):
    return " ".join(f"{x:02x}" for x in b)


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    secs = float(args[0]) if args else 3.0
    label = args[1] if len(args) > 1 else "passive"
    OUT.mkdir(parents=True, exist_ok=True)
    ts = datetime.datetime.now().strftime("%Y%m%d_%H%M%S")
    log = OUT / f"{label}_{ts}.log"
    path = hid.enumerate(VID, PID)[0]["path"]
    d = hid.device()
    d.open_path(path)
    lines = [f"# {label} {ts} secs={secs}"]
    if "--no-feature" not in sys.argv:
        for rid, ln in FEATURE_IDS.items():
            try:
                r = bytes(d.get_feature_report(rid, ln))
                lines.append(f"FEATURE 0x{rid:02X} len={len(r)}: {hx(r)}")
            except Exception as e:  # noqa: BLE001
                lines.append(f"FEATURE 0x{rid:02X} error {e!r}")
        print("\n".join(lines))
    d.set_nonblocking(True)
    last = {}
    counts = {}
    t0 = time.perf_counter()
    while (t := time.perf_counter() - t0) < secs:
        r = d.read(64)
        if not r:
            time.sleep(0.0005)
            continue
        r = bytes(r)
        rid = r[0]
        counts[rid] = counts.get(rid, 0) + 1
        if last.get(rid) != r:
            last[rid] = r
            line = f"{t * 1000:9.1f} {rid:02x} {hx(r)}"
            lines.append(line)
            print(line)
    d.close()
    lines.append("# report counts (incl. duplicates): " +
                 ", ".join(f"0x{k:02X}={v}" for k, v in sorted(counts.items())))
    print(lines[-1])
    log.write_text("\n".join(lines) + "\n")
    print(f"wrote {log}")


if __name__ == "__main__":
    main()
