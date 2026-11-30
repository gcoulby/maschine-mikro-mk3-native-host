"""Read-only enumeration of the Maschine Mikro MK3 HID interface on Windows.

Sends nothing to the device. Opens the HID path with access=0 (query only),
which works even if the NI service holds the device.

Outputs:
  captures/descriptors/hid_enum_<timestamp>.json  - hidapi info + HidP caps
  captures/descriptors/hid_report_descriptor_reconstructed_<ts>.bin
      - hidapi's get_report_descriptor(). On Windows this is RECONSTRUCTED
        from preparsed data by hidapi, not the raw bytes the device sent.
        Treat as approximate; the raw descriptor comes from a USBPcap capture.

Usage: .venv/Scripts/python tools/enumerate_hid.py
"""
import ctypes
import ctypes.wintypes as wt
import datetime
import json
import pathlib
import sys

import hid

VID, PID = 0x17CC, 0x1700
OUT = pathlib.Path(__file__).resolve().parent.parent / "captures" / "descriptors"

# ---- Win32 HID caps via ctypes -------------------------------------------
hidp = ctypes.WinDLL("hid.dll")
k32 = ctypes.WinDLL("kernel32.dll", use_last_error=True)
k32.CreateFileW.restype = wt.HANDLE
HIDP_STATUS_SUCCESS = 0x00110000
REPORT_TYPES = {0: "input", 1: "output", 2: "feature"}


class HIDP_CAPS(ctypes.Structure):
    _fields_ = [("Usage", wt.USHORT), ("UsagePage", wt.USHORT),
                ("InputReportByteLength", wt.USHORT),
                ("OutputReportByteLength", wt.USHORT),
                ("FeatureReportByteLength", wt.USHORT),
                ("Reserved", wt.USHORT * 17),
                ("NumberLinkCollectionNodes", wt.USHORT),
                ("NumberInputButtonCaps", wt.USHORT),
                ("NumberInputValueCaps", wt.USHORT),
                ("NumberInputDataIndices", wt.USHORT),
                ("NumberOutputButtonCaps", wt.USHORT),
                ("NumberOutputValueCaps", wt.USHORT),
                ("NumberOutputDataIndices", wt.USHORT),
                ("NumberFeatureButtonCaps", wt.USHORT),
                ("NumberFeatureValueCaps", wt.USHORT),
                ("NumberFeatureDataIndices", wt.USHORT)]


class _Range(ctypes.Structure):
    _fields_ = [("UsageMin", wt.USHORT), ("UsageMax", wt.USHORT),
                ("StringMin", wt.USHORT), ("StringMax", wt.USHORT),
                ("DesignatorMin", wt.USHORT), ("DesignatorMax", wt.USHORT),
                ("DataIndexMin", wt.USHORT), ("DataIndexMax", wt.USHORT)]


class _Common(ctypes.Structure):
    _fields_ = [("UsagePage", wt.USHORT), ("ReportID", ctypes.c_ubyte),
                ("IsAlias", ctypes.c_ubyte), ("BitField", wt.USHORT),
                ("LinkCollection", wt.USHORT), ("LinkUsage", wt.USHORT),
                ("LinkUsagePage", wt.USHORT), ("IsRange", ctypes.c_ubyte),
                ("IsStringRange", ctypes.c_ubyte),
                ("IsDesignatorRange", ctypes.c_ubyte),
                ("IsAbsolute", ctypes.c_ubyte)]


class HIDP_BUTTON_CAPS(ctypes.Structure):
    _anonymous_ = ("c",)
    _fields_ = [("c", _Common), ("ReportCount", wt.USHORT),
                ("Reserved2", wt.USHORT), ("Reserved", wt.ULONG * 9),
                ("Range", _Range)]


class HIDP_VALUE_CAPS(ctypes.Structure):
    _anonymous_ = ("c",)
    _fields_ = [("c", _Common), ("HasNull", ctypes.c_ubyte),
                ("Reserved", ctypes.c_ubyte), ("BitSize", wt.USHORT),
                ("ReportCount", wt.USHORT), ("Reserved2", wt.USHORT * 5),
                ("UnitsExp", wt.ULONG), ("Units", wt.ULONG),
                ("LogicalMin", wt.LONG), ("LogicalMax", wt.LONG),
                ("PhysicalMin", wt.LONG), ("PhysicalMax", wt.LONG),
                ("Range", _Range)]


assert ctypes.sizeof(HIDP_BUTTON_CAPS) == 72
assert ctypes.sizeof(HIDP_VALUE_CAPS) == 72


def _common(c):
    d = {k: getattr(c, k) for k, _ in _Common._fields_}
    r = c.Range
    if c.IsRange:
        d["Usage"] = [r.UsageMin, r.UsageMax]
        d["DataIndex"] = [r.DataIndexMin, r.DataIndexMax]
    else:  # NotRange: Usage at UsageMin slot, DataIndex at DataIndexMin slot
        d["Usage"] = r.UsageMin
        d["DataIndex"] = r.DataIndexMin
    return d


def hidp_caps(path: bytes):
    h = k32.CreateFileW(path.decode(), 0, 3, None, 3, 0, None)  # access=0
    if h in (None, wt.HANDLE(-1).value):
        return {"error": f"CreateFile failed, winerr={ctypes.get_last_error()}"}
    try:
        pp = ctypes.c_void_p()
        if not hidp.HidD_GetPreparsedData(h, ctypes.byref(pp)):
            return {"error": "HidD_GetPreparsedData failed"}
        try:
            caps = HIDP_CAPS()
            assert hidp.HidP_GetCaps(pp, ctypes.byref(caps)) == HIDP_STATUS_SUCCESS
            out = {k: getattr(caps, k) for k, _ in HIDP_CAPS._fields_ if k != "Reserved"}
            for rt, name in REPORT_TYPES.items():
                cap = name.capitalize()
                nb = getattr(caps, f"Number{cap}ButtonCaps")
                nv = getattr(caps, f"Number{cap}ValueCaps")
                btns, vals = [], []
                if nb:
                    arr = (HIDP_BUTTON_CAPS * nb)()
                    n = wt.USHORT(nb)
                    hidp.HidP_GetButtonCaps(rt, arr, ctypes.byref(n), pp)
                    btns = [{**_common(b), "ReportCount": b.ReportCount} for b in arr[: n.value]]
                if nv:
                    arr = (HIDP_VALUE_CAPS * nv)()
                    n = wt.USHORT(nv)
                    hidp.HidP_GetValueCaps(rt, arr, ctypes.byref(n), pp)
                    vals = [{**_common(v), **{k: getattr(v, k) for k in
                             ("BitSize", "ReportCount", "LogicalMin", "LogicalMax",
                              "PhysicalMin", "PhysicalMax", "HasNull")}}
                            for v in arr[: n.value]]
                out[f"{name}_button_caps"] = btns
                out[f"{name}_value_caps"] = vals
            return out
        finally:
            hidp.HidD_FreePreparsedData(pp)
    finally:
        k32.CloseHandle(h)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    ts = datetime.datetime.now().strftime("%Y%m%d_%H%M%S")
    devs = hid.enumerate(VID, PID)
    if not devs:
        sys.exit("No 17CC:1700 HID interface found")
    result = []
    for d in devs:
        entry = {k: (v.decode(errors="replace") if isinstance(v, bytes) else v)
                 for k, v in d.items()}
        entry["hidp"] = hidp_caps(d["path"])
        # Try a hidapi open (read/write share). Only used for the descriptor
        # getter; nothing is written or read from the device's endpoints.
        try:
            dev = hid.device()
            dev.open_path(d["path"])
            try:
                desc = bytes(dev.get_report_descriptor())
                fn = OUT / f"hid_report_descriptor_reconstructed_{ts}.bin"
                fn.write_bytes(desc)
                entry["reconstructed_report_descriptor_file"] = fn.name
                entry["reconstructed_report_descriptor_len"] = len(desc)
            except Exception as e:  # noqa: BLE001
                entry["reconstructed_report_descriptor_error"] = repr(e)
            dev.close()
            entry["hidapi_open"] = "ok"
        except Exception as e:  # noqa: BLE001
            entry["hidapi_open"] = f"failed: {e!r}"
        result.append(entry)
    fn = OUT / f"hid_enum_{ts}.json"
    fn.write_text(json.dumps(result, indent=2))
    print(json.dumps(result, indent=2))
    print(f"\nwrote {fn}")


if __name__ == "__main__":
    main()
