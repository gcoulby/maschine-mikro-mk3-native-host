"""Unattended input recorder for the Mikro MK3. Read-only, no prompts.

Logs every input report until --minutes elapse or the file
captures/hidlogs/STOP exists. Use the device whenever you like while it runs.

Outputs:
  captures/hidlogs/session_<ts>.log    raw, every report: "t_ms id hex" (evidence, never edit)
  derived/session_<ts>_bursts.txt      auto-analysis: activity split into bursts
                                       by >GAP s of silence, with changed bits/bytes per burst

Only reads: GET_REPORT input 0x01 for a baseline (same request NI makes), then
interrupt IN reports.

Usage: .venv/Scripts/python tools/record_input.py [--minutes 30] [--gap 1.5]
       .venv/Scripts/python tools/record_input.py --analyse captures/hidlogs/session_X.log
"""
import argparse
import datetime
import pathlib
import time

import hid

VID, PID = 0x17CC, 0x1700
ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "captures" / "hidlogs"
DER = ROOT / "derived"


def hx(b):
    return " ".join(f"{x:02x}" for x in b)


# ---- analysis -------------------------------------------------------------
def load(log):
    out = []
    for ln in pathlib.Path(log).read_text().splitlines():
        if not ln.strip() or ln.startswith("#"):
            continue
        parts = ln.split()
        out.append((float(parts[0]) / 1000, bytes.fromhex("".join(parts[2:]))))
    return out


def analyse(reports, gap):
    lines = []
    bursts, cur = [], []
    for t, r in reports:
        if cur and t - cur[-1][0] > gap:
            bursts.append(cur)
            cur = []
        cur.append((t, r))
    if cur:
        bursts.append(cur)
    lines.append(f"# {len(reports)} reports, {len(bursts)} bursts (gap > {gap}s)\n")
    prev = {}
    for i, b in enumerate(bursts):
        t0, t1 = b[0][0], b[-1][0]
        ids = {}
        for _, r in b:
            ids.setdefault(r[0], []).append(r)
        lines.append(f"== burst {i}: t={t0:.2f}..{t1:.2f}s ({t1 - t0:.2f}s), "
                     + ", ".join(f"0x{k:02X}x{len(v)}" for k, v in ids.items()))
        for rid, rs in ids.items():
            base = prev.get(rid, bytes(len(rs[0])))
            n = max(len(r) for r in rs)
            changed_bits, byte_ranges = set(), {}
            for r in rs:
                for o in range(1, len(r)):
                    x = r[o] ^ (base[o] if o < len(base) else 0)
                    for bit in range(8):
                        if x >> bit & 1:
                            changed_bits.add((o, bit))
                    if o < len(base) and r[o] != base[o] or r[o]:
                        lo, hi = byte_ranges.get(o, (255, 0))
                        byte_ranges[o] = (min(lo, r[o]), max(hi, r[o]))
            if rid == 0x01:
                bits = sorted(changed_bits)
                btn = [f"b{o}.{bit}" for o, bit in bits if 1 <= o <= 6]
                lines.append(f"   0x01 button bits toggled: {' '.join(btn) or '-'}")
                if any(o == 7 for o, _ in bits):
                    vals = [(r[7] & 0xF, r[7] >> 4) for r in rs if len(r) > 7]
                    lines.append(f"   0x01 byte7 nibbles (lo,hi) seq: {vals[:40]}")
                for k, o in enumerate((8, 10, 12)):
                    vals = [int.from_bytes(r[o:o + 2], "little") for r in rs if len(r) > o + 1]
                    if len(set(vals)) > 1 or (vals and vals[0]):
                        lines.append(f"   0x01 u16[{k}] @off{o}: min={min(vals)} max={max(vals)} "
                                     f"first..last={vals[0]}..{vals[-1]} n_distinct={len(set(vals))}")
            else:
                active = sorted(byte_ranges)
                lines.append(f"   0x{rid:02X} active offsets: "
                             + " ".join(f"{o}[{lo}..{hi}]" for o, (lo, hi) in sorted(byte_ranges.items())))
                seen = []
                for r in rs:
                    if r not in seen:
                        seen.append(r)
                for r in seen[:6]:
                    lines.append(f"     {hx(r[:max(active[-1] + 1, 8) if active else 8])}")
                if len(seen) > 6:
                    lines.append(f"     ... {len(seen) - 6} more distinct")
            prev[rid] = rs[-1]
        lines.append("")
    return "\n".join(lines)


# ---- recording ------------------------------------------------------------
def record(minutes, gap):
    RAW.mkdir(parents=True, exist_ok=True)
    DER.mkdir(parents=True, exist_ok=True)
    stop = RAW / "STOP"
    stop.unlink(missing_ok=True)
    ts = datetime.datetime.now().strftime("%Y%m%d_%H%M%S")
    raw = RAW / f"session_{ts}.log"
    devs = hid.enumerate(VID, PID)
    if not devs:
        raise SystemExit("Mikro MK3 HID interface not found")
    d = hid.device()
    d.open_path(devs[0]["path"])
    reports = []
    with raw.open("w") as f:
        f.write(f"# session {ts} minutes={minutes}\n")
        try:
            base = bytes(d.get_input_report(0x01, 14))
            f.write(f"# baseline GET_REPORT IN 0x01: {hx(base)}\n")
        except Exception as e:  # noqa: BLE001
            f.write(f"# baseline failed: {e!r}\n")
        t0 = time.perf_counter()
        last_flush = t0
        while time.perf_counter() - t0 < minutes * 60 and not stop.exists():
            r = d.read(64, 200)
            now = time.perf_counter()
            if r:
                r = bytes(r)
                t = now - t0
                reports.append((t, r))
                f.write(f"{t * 1000:10.1f} {r[0]:02x} {hx(r)}\n")
            if now - last_flush > 2:
                f.flush()
                last_flush = now
    d.close()
    stop.unlink(missing_ok=True)
    out = DER / f"session_{ts}_bursts.txt"
    out.write_text(analyse(reports, gap))
    print(f"raw: {raw}\nanalysis: {out}\nreports: {len(reports)}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--minutes", type=float, default=30)
    ap.add_argument("--gap", type=float, default=1.5)
    ap.add_argument("--analyse")
    a = ap.parse_args()
    if a.analyse:
        print(analyse(load(a.analyse), a.gap))
    else:
        record(a.minutes, a.gap)


if __name__ == "__main__":
    main()
