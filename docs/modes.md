# Native vs MIDI mode

## What we know

- The USB descriptor has **no USB-MIDI (Audio class 01/03) interface**. Only
  HID (IF0) and DFU runtime (IF1). CONFIRMED,
  `captures/descriptors/usb_config0_20261130_090530.bin`.
- So the CLAUDE.md starting assumption ("in MIDI mode the device presents as
  class-compliant USB MIDI") is **wrong for the mode the device was in on
  2026-11-30**. The only alternative would be the device re-enumerating with
  a different descriptor in MIDI mode, which has not been observed.
- On 2026-11-30, the only MIDI ports named "Maschine Mikro MK3" were Bome
  virtual ports (`BOMEBUS\BomeMIDI\01`). No NI-created MIDI port was present.

## HYPOTHESIS

MIDI mode is implemented in software by NIHardwareService: it reads the same
HID reports and emits MIDI on a virtual port it creates. If that's right,
"switching modes" is a host-side state and the device itself does not change.

## Cheapest tests

1. Enter MIDI mode on the device (method TBD: check the Mikro MK3 manual /
   Controller Editor; reportedly a SHIFT+button combo, unverified). Then:
   - re-run `tools/dump_usb_descriptors.py`. Did the config descriptor change?
   - list MIDI devices. Did NI create a port?
   - re-run `tools/capture_actions.py pad01`. Are HID reports the same?
2. Stop NIHardwareService (needs admin, ask first) and see what the device
   shows / whether it still sends HID input.
