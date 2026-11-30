"""Decode Mikro MK3 input reports from a hidapi log into readable events.

Layout used here is the CURRENT HYPOTHESIS from docs/protocol.md; this tool
exists to test it. Input: a log written by record_input.py / capture_actions.py
("t_ms id hex..." lines).

Usage: python tools/decode_input.py <log> [--from SECONDS] [--to SECONDS] [--raw02]
"""
import argparse
import pathlib


def load(path, t_from, t_to):
    for ln in pathlib.Path(path).read_text().splitlines():
        if not ln.strip() or ln.startswith("#"):
            continue
        p = ln.split()
        t = float(p[0]) / 1000
        if t_from <= t <= t_to:
            yield t, bytes.fromhex("".join(p[2:]))


def decode_01(r):
    buttons = int.from_bytes(r[1:7], "little")  # 48 bits, bit n = byte 1+n//8, bit n%8
    return dict(buttons=buttons, enc=r[7] & 0x0F, nib_hi=r[7] >> 4,
                u0=int.from_bytes(r[8:10], "little"),
                u1=int.from_bytes(r[10:12], "little"),
                u2=int.from_bytes(r[12:14], "little"))


def decode_02(r):
    """HYPOTHESIS: up to 21 entries of (index, flags<<4 | value_hi, value_lo)."""
    out = []
    for o in range(1, len(r) - 2, 3):
        idx, a, b = r[o], r[o + 1], r[o + 2]
        if idx == 0 and a == 0 and b == 0:
            break
        out.append((idx, a >> 4, ((a & 0x0F) << 8) | b))
    return out


# Report 0x01 button bits -> name. Source: session_20261130_094655.log,
# t=388-417, press order vs the user's list. All CONFIRMED (protocol.md 3.1a).
BUTTONS = {
    "b1.0": "MASCHINE", "b1.1": "FAVORITES", "b1.2": "SEARCH", "b1.3": "VOLUME",
    "b1.4": "SWING", "b1.5": "TEMPO", "b1.6": "PLUGIN", "b1.7": "SAMPLE",
    "b2.0": "LEFT", "b2.1": "RIGHT", "b2.2": "PITCH", "b2.3": "MOD",
    "b2.4": "PERFORM", "b2.5": "NOTES", "b2.6": "GROUP", "b2.7": "AUTO",
    "b3.0": "LOCK", "b3.1": "NOTE_REPEAT", "b3.2": "RESTART", "b3.3": "ERASE",
    "b3.4": "TAP", "b3.5": "FOLLOW", "b3.6": "PLAY", "b3.7": "REC",
    "b4.0": "STOP", "b4.1": "SHIFT", "b4.2": "FIXED_VEL", "b4.3": "PAD_MODE",
    "b4.4": "KEYBOARD", "b4.5": "CHORDS", "b4.6": "STEP", "b4.7": "SCENE",
    "b5.0": "PATTERN", "b5.1": "EVENTS", "b5.2": "VARIATION", "b5.3": "DUPLICATE",
    "b5.4": "SELECT", "b5.5": "SOLO", "b5.6": "MUTE", "b5.7": "ENCODER_PUSH",
    "b6.0": "ENCODER_TOUCH",
}


def pad_number(idx):
    """Report 0x02 index -> pad 1..16 (1 = bottom-left, counting row by row upward).
    idx is row-major from the top-left. CONFIRMED for all 16 (protocol.md 3.1b)."""
    row, col = divmod(idx, 4)
    return (3 - row) * 4 + col + 1


def bitname(n):
    b = f"b{1 + n // 8}.{n % 8}"
    return f"{b} {BUTTONS.get(b, '')}".rstrip()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("log")
    ap.add_argument("--from", dest="t_from", type=float, default=0)
    ap.add_argument("--to", dest="t_to", type=float, default=1e12)
    ap.add_argument("--raw02", action="store_true", help="print every 0x02 report decoded")
    a = ap.parse_args()

    prev = None
    pad_peak = {}       # idx -> (t_start, peak, flags seen)
    for t, r in load(a.log, a.t_from, a.t_to):
        if r[0] == 0x01 and len(r) >= 14:
            d = decode_01(r)
            if prev is None:
                prev = dict(d, buttons=0, enc=d["enc"], u1=0)
            ch = d["buttons"] ^ prev["buttons"]
            for n in range(48):
                if ch >> n & 1:
                    print(f"{t:9.3f} BTN {bitname(n)} {'down' if d['buttons'] >> n & 1 else 'up'}")
            if d["enc"] != prev["enc"]:
                delta = ((d["enc"] - prev["enc"] + 8) % 16) - 8
                print(f"{t:9.3f} ENC pos={d['enc']:2} delta={delta:+d}")
            if d["nib_hi"] != prev["nib_hi"]:
                print(f"{t:9.3f} NIB_HI {d['nib_hi']}")
            if d["u1"] != prev["u1"] or d["u2"] != prev["u2"]:
                print(f"{t:9.3f} STRIP u1={d['u1']:3} u2={d['u2']:3} u0(ts?)={d['u0']}")
            prev = d
        elif r[0] == 0x02:
            ents = decode_02(r)
            if a.raw02:
                print(f"{t:9.3f} PAD " + " ".join(f"[{i:2} f{f:x} {v:4}]" for i, f, v in ents))
            for i, f, v in ents:
                s = pad_peak.get(i)
                if s is None:
                    pad_peak[i] = [t, v, {f}, 1]
                else:
                    s[1] = max(s[1], v)
                    s[2].add(f)
                    s[3] += 1
                if v == 0 and i in pad_peak:   # entry with value 0 = release? (HYPOTHESIS)
                    s = pad_peak.pop(i)
                    print(f"{t:9.3f} PAD idx={i:2} pad={pad_number(i):2} hit start={s[0]:.3f} peak={s[1]} "
                          f"flags={sorted(s[2])} n={s[3]}")
    for i, s in pad_peak.items():
        print(f"   (open) PAD idx={i:2} start={s[0]:.3f} peak={s[1]} flags={sorted(s[2])} n={s[3]}")


if __name__ == "__main__":
    main()
