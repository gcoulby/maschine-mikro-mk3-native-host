"""Dump raw USB descriptors for the Mikro MK3 via the parent hub (no admin).

Uses IOCTL_USB_GET_DESCRIPTOR_FROM_NODE_CONNECTION on the hub, the same
mechanism USBView uses. Only standard GET_DESCRIPTOR (bRequest=0x06) reads
are issued. Nothing is written to the device, and the DFU interface is not
addressed (only its descriptors, which are part of the config descriptor).

Usage:
  .venv/Scripts/python tools/dump_usb_descriptors.py <hub_instance_id> <port>
e.g.
  .venv/Scripts/python tools/dump_usb_descriptors.py "USB\\VID_05E3&PID_0608\\8&12075eed&0&17" 1

Find hub/port with:
  Get-PnpDeviceProperty -InstanceId 'USB\\VID_17CC&PID_1700\\<serial>' \
      -KeyName DEVPKEY_Device_Parent,DEVPKEY_Device_Address
"""
import ctypes
import ctypes.wintypes as wt
import datetime
import pathlib
import struct
import sys

OUT = pathlib.Path(__file__).resolve().parent.parent / "captures" / "descriptors"
GUID_HUB = "{f18a0e88-c30c-11d0-8815-00a0c906bed8}"
IOCTL_GET_DESC = 0x220410
GET_DESCRIPTOR = 0x06

k32 = ctypes.WinDLL("kernel32.dll", use_last_error=True)
k32.CreateFileW.restype = wt.HANDLE
k32.DeviceIoControl.argtypes = [wt.HANDLE, wt.DWORD, ctypes.c_void_p, wt.DWORD,
                                ctypes.c_void_p, wt.DWORD,
                                ctypes.POINTER(wt.DWORD), ctypes.c_void_p]


def open_hub(instance_id: str):
    path = "\\\\?\\" + instance_id.replace("\\", "#") + "#" + GUID_HUB
    h = k32.CreateFileW(path, 0x40000000, 2, None, 3, 0, None)  # GENERIC_WRITE
    if h == wt.HANDLE(-1).value:
        sys.exit(f"open hub failed ({ctypes.get_last_error()}): {path}")
    return h


def get_desc(h, port, bm, wvalue, windex, wlength):
    hdr = struct.pack("<IBBHHH", port, bm, GET_DESCRIPTOR, wvalue, windex, wlength)
    buf = ctypes.create_string_buffer(hdr + b"\0" * wlength)
    ret = wt.DWORD()
    ok = k32.DeviceIoControl(h, IOCTL_GET_DESC, buf, len(buf), buf, len(buf),
                             ctypes.byref(ret), None)
    if not ok:
        return None, ctypes.get_last_error()
    return buf.raw[12: ret.value], 0


def main():
    hub_id, port = sys.argv[1], int(sys.argv[2])
    OUT.mkdir(parents=True, exist_ok=True)
    ts = datetime.datetime.now().strftime("%Y%m%d_%H%M%S")
    h = open_hub(hub_id)
    log = [f"# raw USB descriptors via hub IOCTL, {ts}", f"# hub={hub_id} port={port}", ""]

    def save(name, data):
        (OUT / f"usb_{name}_{ts}.bin").write_bytes(data)
        log.append(f"[{name}] len={len(data)}")
        for i in range(0, len(data), 16):
            log.append(f"  {i:04x}: " + " ".join(f"{b:02x}" for b in data[i:i + 16]))
        log.append("")

    dev, err = get_desc(h, port, 0x80, 0x0100, 0, 18)
    if dev is None:
        sys.exit(f"device descriptor failed, winerr={err}")
    save("device", dev)
    bcd_usb, = struct.unpack_from("<H", dev, 2)
    i_mfr, i_prod, i_ser, n_cfg = dev[14], dev[15], dev[16], dev[17]

    cfg_hdr, _ = get_desc(h, port, 0x80, 0x0200, 0, 9)
    total, = struct.unpack_from("<H", cfg_hdr, 2)
    cfg, _ = get_desc(h, port, 0x80, 0x0200, 0, total)
    save("config0", cfg)

    # walk config for string indices + HID descriptors
    str_idx = {i_mfr, i_prod, i_ser, cfg[6]}
    hid_reports = []  # (interface, length)
    cur_if = None
    i = 0
    while i < len(cfg):
        ln, typ = cfg[i], cfg[i + 1]
        if ln == 0:
            break
        if typ == 0x04:
            cur_if = cfg[i + 2]
            str_idx.add(cfg[i + 8])
        elif typ == 0x21 and ln >= 9 and cfg[i + 6] == 0x22:  # HID desc
            hid_reports.append((cur_if, struct.unpack_from("<H", cfg, i + 7)[0]))
        i += ln
    str_idx.discard(0)

    langs, _ = get_desc(h, port, 0x80, 0x0300, 0, 255)
    save("string0_langids", langs or b"")
    lang = struct.unpack_from("<H", langs, 2)[0] if langs and len(langs) >= 4 else 0x0409
    for idx in sorted(str_idx):
        s, err = get_desc(h, port, 0x80, 0x0300 | idx, lang, 255)
        if s:
            save(f"string{idx}", s)
            log.append(f"  -> string {idx} = {s[2:].decode('utf-16-le', 'replace')!r}\n")
        else:
            log.append(f"[string{idx}] failed winerr={err}\n")

    if bcd_usb >= 0x0201:
        bos_hdr, err = get_desc(h, port, 0x80, 0x0F00, 0, 5)
        if bos_hdr:
            bos, _ = get_desc(h, port, 0x80, 0x0F00, 0, struct.unpack_from("<H", bos_hdr, 2)[0])
            save("bos", bos)
        else:
            log.append(f"[bos] failed winerr={err}\n")

    # Raw HID report descriptor: interface-recipient GET_DESCRIPTOR(0x22).
    # The hub driver may refuse non-device recipients; if so, fall back to USBPcap.
    for itf, ln in hid_reports:
        for bm in (0x81, 0x80):
            rd, err = get_desc(h, port, bm, 0x2200, itf, ln)
            if rd:
                save(f"hid_report_descriptor_if{itf}_bm{bm:02x}", rd)
                break
            log.append(f"[hid report desc if{itf} bm={bm:02x}] failed winerr={err}\n")

    k32.CloseHandle(h)
    txt = OUT / f"usb_descriptors_{ts}.txt"
    txt.write_text("\n".join(log))
    print("\n".join(log))
    print(f"wrote {txt}")


if __name__ == "__main__":
    main()
