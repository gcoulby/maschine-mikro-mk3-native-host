"""Turn a USBPcap capture into readable Mikro MK3 events. Pure Python, no deps.

Handles classic pcap and pcapng with linktype 249 (USBPCAP). Finds the Mikro by
its device descriptor (VID 17CC / PID 1700) and prints only that device's
traffic: control transfers (setup + data), interrupt OUT (host->device) and
interrupt IN (device->host) payloads with report IDs.

Usage:
  python tools/pcap_events.py <capture> [--summary] [--hid-desc OUT.bin]
    --summary    : counts per (direction, endpoint, report id) + first example
    --hid-desc F : write the raw HID report descriptor (GET_DESCRIPTOR 0x22
                   response) to F and pretty-print it

Never write output into captures/ (raw only). Use derived/.
"""
import argparse
import collections
import pathlib
import struct
import sys

LINKTYPE_USBPCAP = 249
XFER = {0: "ISO", 1: "INT", 2: "CTRL", 3: "BULK"}


# ---- pcap / pcapng reading ----------------------------------------------
def read_packets(path):
    data = pathlib.Path(path).read_bytes()
    magic = data[:4]
    if magic in (b"\xd4\xc3\xb2\xa1", b"\x4d\x3c\xb2\xa1"):
        nano = magic == b"\x4d\x3c\xb2\xa1"
        linktype, = struct.unpack_from("<I", data, 20)
        if linktype != LINKTYPE_USBPCAP:
            sys.exit(f"linktype {linktype}, expected 249")
        off = 24
        while off + 16 <= len(data):
            sec, frac, incl, _ = struct.unpack_from("<IIII", data, off)
            off += 16
            yield sec + frac / (1e9 if nano else 1e6), data[off: off + incl]
            off += incl
    elif magic == b"\x0a\x0d\x0d\x0a":
        off, tsres = 0, {}
        ifaces = []
        while off + 12 <= len(data):
            btype, blen = struct.unpack_from("<II", data, off)
            body = data[off + 8: off + blen - 4]
            if btype == 1:  # IDB
                lt, = struct.unpack_from("<H", body, 0)
                res = 1e-6
                o = 8
                while o + 4 <= len(body):
                    code, ln = struct.unpack_from("<HH", body, o)
                    if code == 0:
                        break
                    if code == 9:
                        v = body[o + 4]
                        res = 2 ** -(v & 0x7F) if v & 0x80 else 10 ** -v
                    o += 4 + ((ln + 3) & ~3)
                ifaces.append((lt, res))
            elif btype == 6:  # EPB
                iid, th, tl, cap, _ = struct.unpack_from("<IIIII", body, 0)
                lt, res = ifaces[iid]
                if lt == LINKTYPE_USBPCAP:
                    yield ((th << 32) | tl) * res, body[20: 20 + cap]
            off += blen
    else:
        sys.exit("unknown capture format")


# ---- USBPcap pseudo-header ----------------------------------------------
def parse_usbpcap(pkt):
    hlen, irp, status, func, info, bus, dev, ep, xfer, dlen = struct.unpack_from(
        "<HQIHBHHBBI", pkt, 0)
    stage = pkt[27] if xfer == 2 and hlen >= 28 else None
    return dict(irp=irp, status=status, func=func, completion=bool(info & 1),
                bus=bus, dev=dev, ep=ep, xfer=xfer, stage=stage,
                data=pkt[hlen: hlen + dlen])


def hx(b):
    return " ".join(f"{x:02x}" for x in b)


def describe_setup(s):
    bm, br, wv, wi, wl = struct.unpack("<BBHHH", s[:8])
    std = {0x06: "GET_DESCRIPTOR", 0x09: "SET_CONFIGURATION", 0x0B: "SET_INTERFACE",
           0x00: "GET_STATUS", 0x01: "CLEAR_FEATURE", 0x03: "SET_FEATURE",
           0x08: "GET_CONFIGURATION", 0x05: "SET_ADDRESS"}
    hidreq = {0x01: "GET_REPORT", 0x02: "GET_IDLE", 0x03: "GET_PROTOCOL",
              0x09: "SET_REPORT", 0x0A: "SET_IDLE", 0x0B: "SET_PROTOCOL"}
    kind = (bm >> 5) & 3
    name = (std if kind == 0 else hidreq if kind == 1 else {}).get(br, f"req{br:02x}")
    extra = ""
    if kind == 1 and br in (1, 9):
        extra = f" type={['?', 'IN', 'OUT', 'FEAT'][wv >> 8 & 3]} id=0x{wv & 0xFF:02X}"
    if kind == 0 and br == 6:
        extra = f" desc=0x{wv >> 8:02X} idx={wv & 0xFF}"
    return f"bm={bm:02x} {name}{extra} wValue={wv:04x} wIndex={wi:04x} wLength={wl}"


# ---- HID report descriptor pretty-printer --------------------------------
MAIN = {0x8: "Input", 0x9: "Output", 0xB: "Feature", 0xA: "Collection", 0xC: "End Collection"}
GLOBAL = {0x0: "Usage Page", 0x1: "Logical Min", 0x2: "Logical Max", 0x3: "Physical Min",
          0x4: "Physical Max", 0x5: "Unit Exponent", 0x6: "Unit", 0x7: "Report Size",
          0x8: "Report ID", 0x9: "Report Count", 0xA: "Push", 0xB: "Pop"}
LOCAL = {0x0: "Usage", 0x1: "Usage Min", 0x2: "Usage Max"}


def pretty_hid(desc):
    out, i, depth = [], 0, 0
    while i < len(desc):
        b = desc[i]
        if b == 0xFE:  # long item
            ln = desc[i + 1]
            out.append(f"{i:04x}: long item len={ln}")
            i += 3 + ln
            continue
        size = [0, 1, 2, 4][b & 3]
        typ, tag = (b >> 2) & 3, b >> 4
        raw = desc[i + 1: i + 1 + size]
        val = int.from_bytes(raw, "little") if raw else 0
        name = {0: MAIN, 1: GLOBAL, 2: LOCAL}.get(typ, {}).get(tag, f"type{typ}tag{tag:x}")
        if typ == 0 and tag == 0xC:
            depth -= 1
        sval = f"0x{val:0{2 * size}X}" if size else ""
        if typ == 0 and tag in (8, 9, 0xB):
            flags = ["Cnst" if val & 1 else "Data", "Var" if val & 2 else "Arr",
                     "Rel" if val & 4 else "Abs"]
            sval += " (" + ",".join(flags) + ")"
        out.append(f"{i:04x}: {hx(desc[i:i + 1 + size]):<15} {'  ' * depth}{name} {sval}")
        if typ == 0 and tag == 0xA:
            depth += 1
        i += 1 + size
    return "\n".join(out)


# ---- main ---------------------------------------------------------------
def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("capture")
    ap.add_argument("--summary", action="store_true")
    ap.add_argument("--hid-desc")
    ap.add_argument("--all-devices", action="store_true", help="don't filter to the Mikro")
    a = ap.parse_args()

    pkts = [(t, parse_usbpcap(p)) for t, p in read_packets(a.capture)]
    if not pkts:
        sys.exit("no packets")
    t0 = pkts[0][0]

    # pair control setups with completions by IRP id, find Mikro addresses
    setups = {}
    mikro = set()
    for _, p in pkts:
        if p["xfer"] == 2 and not p["completion"] and len(p["data"]) >= 8:
            setups[p["irp"]] = p["data"][:8]
        if p["xfer"] == 2 and p["completion"]:
            d = p["data"]
            if len(d) >= 12 and d[0] == 0x12 and d[1] == 0x01 and d[8:12] == b"\xcc\x17\x00\x17":
                mikro.add((p["bus"], p["dev"]))
    if not mikro and not a.all_devices:
        sys.exit("Mikro device descriptor not found in capture (use --all-devices to see everything)")
    print(f"# Mikro at (bus, address): {sorted(mikro)}; {len(pkts)} packets total")

    summary = collections.OrderedDict()
    hid_desc = None
    for t, p in pkts:
        if not a.all_devices and (p["bus"], p["dev"]) not in mikro:
            continue
        rt = t - t0
        x = XFER.get(p["xfer"], "?")
        d = p["data"]
        if p["xfer"] == 2:
            if not p["completion"]:
                s = d[:8]
                line = f"{rt:10.6f} CTRL SETUP dev={p['dev']} {describe_setup(s)}"
                if len(d) > 8:
                    line += f"\n{'':10} OUT data ({len(d) - 8}): {hx(d[8:])}"
                key = ("CTRL", describe_setup(s).split(' wValue')[0])
            else:
                s = setups.get(p["irp"])
                if s and s[0] == 0x81 and s[1] == 0x06 and s[3] == 0x22 and d:
                    hid_desc = d
                if not d and p["status"] == 0:
                    continue  # empty status completions are noise
                line = f"{rt:10.6f} CTRL DONE  dev={p['dev']} status={p['status']:08x} IN data ({len(d)}): {hx(d)}"
                key = None
        else:
            if p["completion"] and not (p["ep"] & 0x80):
                continue  # OUT completion: no payload
            if not p["completion"] and (p["ep"] & 0x80):
                continue  # IN submit: empty buffer
            if not d:
                continue
            dirn = "IN " if p["ep"] & 0x80 else "OUT"
            line = f"{rt:10.6f} {x} {dirn} ep=0x{p['ep']:02x} len={len(d):3} id=0x{d[0]:02X}: {hx(d)}"
            key = (x, dirn, f"ep=0x{p['ep']:02x}", f"id=0x{d[0]:02X}", f"len={len(d)}")
        if key:
            if key not in summary:
                summary[key] = [0, line]
            summary[key][0] += 1
        if not a.summary:
            print(line)

    if a.summary:
        print("\n# summary: count  key  | first example")
        for k, (n, ex) in summary.items():
            print(f"{n:6}  {' '.join(k)}\n        {ex.strip()}")
    if a.hid_desc:
        if hid_desc is None:
            print("\n# no HID report descriptor (GET_DESCRIPTOR 0x22) in this capture")
        else:
            pathlib.Path(a.hid_desc).parent.mkdir(parents=True, exist_ok=True)
            pathlib.Path(a.hid_desc).write_bytes(hid_desc)
            print(f"\n# HID report descriptor: {len(hid_desc)} bytes -> {a.hid_desc}")
            print(pretty_hid(hid_desc))


if __name__ == "__main__":
    main()
