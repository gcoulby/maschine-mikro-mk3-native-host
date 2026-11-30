"""Write a Mikro-only copy of a USBPcap capture (classic pcap, linktype 249).

Full-bus USBPcap captures contain every device on the root hub (keyboards
etc.), so they stay local and gitignored. This keeps only packets whose
(bus, device address) belongs to the Mikro (found by its 17CC:1700 device
descriptor, including USBPcap's injected copy). Packet bytes and timestamps are
unchanged, so frame timings quoted in docs stay valid. Packet *numbers* differ.

Usage: python tools/filter_pcap.py <in.pcapng> [<in2> ...]
       -> captures/usb-mikro/<stem>.mikro.pcap
"""
import pathlib
import struct
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from pcap_events import parse_usbpcap, read_packets  # noqa: E402

OUT = pathlib.Path(__file__).resolve().parent.parent / "captures" / "usb-mikro"


def mikro_addresses(pkts):
    found = set()
    for _, raw in pkts:
        p = parse_usbpcap(raw)
        d = p["data"]
        if p["xfer"] == 2 and p["completion"] and len(d) >= 12 and d[:2] == b"\x12\x01" \
                and d[8:12] == b"\xcc\x17\x00\x17":
            found.add((p["bus"], p["dev"]))
    return found


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for src in sys.argv[1:]:
        pkts = list(read_packets(src))
        addrs = mikro_addresses(pkts)
        if not addrs:
            print(f"skip (no Mikro): {src}")
            continue
        dst = OUT / (pathlib.Path(src).stem + ".mikro.pcap")
        n = 0
        with open(dst, "wb") as f:
            f.write(struct.pack("<IHHiIII", 0xA1B2C3D4, 2, 4, 0, 0, 65535, 249))
            for t, raw in pkts:
                p = parse_usbpcap(raw)
                if (p["bus"], p["dev"]) not in addrs:
                    continue
                sec = int(t)
                usec = int(round((t - sec) * 1e6))
                if usec == 1000000:
                    sec, usec = sec + 1, 0
                f.write(struct.pack("<IIII", sec, usec, len(raw), len(raw)) + raw)
                n += 1
        print(f"{src} -> {dst.name}: {n}/{len(pkts)} packets, Mikro at {sorted(addrs)}")


if __name__ == "__main__":
    main()
