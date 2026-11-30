# Findings log

## 2026-11-30 — session 1: enumeration (step 1)

Setup: Windows 11 26200, device on port 1 of a Genesys 05E3:0608 hub.
NIHardwareService + NIHostIntegrationAgent running (LocalSystem). Maschine 2
installed but not open. Python 3.12 venv at `.venv` with `hidapi` (installed
via uv). Wireshark + USBPcap installed (`C:\Program Files\Wireshark`, not on
PATH).

Done:
- PnP enumeration: VID 17CC / PID 1700 confirmed. Composite: IF0 HID
  (inbox HidUsb), IF1 "Maschine Mikro MK3 DFU" (NI nimm3dfu driver).
- `tools/enumerate_hid.py`: HidP caps → full report-ID map (inputs 01/02,
  outputs 80/E0/F3/F4, features D0/D8/D9/F8). hidapi can open the device
  while NI's service has it open. No exclusive lock.
- `tools/dump_usb_descriptors.py`: raw device, config, string descriptors via
  hub IOCTL, no admin. Config shows only HID + DFU. No bulk, no USB-MIDI.
- Raw HID report descriptor via hub IOCTL: **failed** (winerr 31 for both
  bmRequestType 0x81 and 0x80). Hub driver won't forward it. Needs USBPcap.
- `tools/read_passive.py`: GET_FEATURE on D0/D8/D9/F8 worked. F8 → display
  128×32 1bpp. D8 contains the serial and a 2019-09-23 unix timestamp. D9
  holds a device-unique 25-char string. Redacted in docs, out of scope.
- 3 s idle read: zero input reports. Input is change-driven.
- MIDI check: the "Maschine Mikro MK3" MIDI ports are the user's Bome virtual
  ports, not NI's.

Dead ends / corrections:
- CLAUDE.md assumption of a separate bulk display endpoint: wrong, display is
  HID output `0xE0`.
- CLAUDE.md assumption of class-compliant USB MIDI in MIDI mode: not
  supported by the descriptor. See `modes.md`.

Privacy note: `captures/hidlogs/idle_ni_service_running_20261130_090555.log`
contains the raw D9 string and the serial. Decide before committing.

Next:
- Input captures via `tools/capture_actions.py` (user at device, no admin).
- USBPcap capture (admin) for: raw report descriptor, plug-in handshake,
  NI's LED/display output traffic.

## 2026-11-30: session 1 cont.: first USBPcap captures

- `tools/usbpcap_capture.ps1` ran elevated (user approved via UAC). Hub
  auto-detect via `--extcap-config` matched nothing, so it captured all 5 root
  hubs. **Mikro is on `\\.\USBPcap3`, address 16** (when plugged into the
  current port). Added `-RootHub` and `-Beep` options.
- `pnputil /restart-device` on MI_00 returned "System reboot is needed". The
  restart was partial: NIHardwareService re-ran its connect, but Windows did
  NOT re-read the HID report descriptor. Device back to OK afterwards. Raw
  report descriptor still missing, so next try a physical replug.
- NI reconnect sequence = strings + GET_FEATURE F8/D0 + GET_REPORT IN 01 +
  two 0xE0 display writes (all FF). No writes besides the display. See
  protocol.md section 4.1.
- 0xE0 header looks like x, y_page, w, h_pages (u16 LE). Full-screen = 2 writes.
- Idle 30 s with NI service: zero traffic.
- New tool: `tools/pcap_events.py` (pure-Python USBPcap parser, filters to
  the Mikro by device descriptor).
- `captures/usb/*_USBPcap{1,2,4}_*.pcapng` are 24-byte empty files (other
  hubs, no traffic). `*_USBPcap5_*` contains other devices' traffic, not the
  Mikro. Kept unedited as raw.

## 2026-11-30: session 1 cont.: physical replug

- First replug run (`captures/usb-mikro/replug_20261130_094152.mikro.pcap`): no replug actually
  happened inside the window. Device LastArrivalDate stayed 09:00:14. That
  also shows the earlier pnputil restart never reloaded the device. File kept
  as raw. It's just a 30 s idle capture.
- Second run (`captures/usb-mikro/replug_20261130_094351.mikro.pcap`): clean cold connect, new
  address 19. **Raw 495 B HID report descriptor captured** and extracted to
  `derived/hid_report_descriptor_raw.{bin,txt}`. It matches the HidP caps.
  SET_IDLE stalls (normal). After enumeration NI only reads (F8, D0, IN 01,
  D0) and clears the display. No vendor or init command anywhere.
- Step 1 (enumerate) now complete apart from "MIDI mode" descriptors (test
  in modes.md).

## 2026-11-30: session 1 cont.: first input decode

- Guided captures at 09:33 (`pad01_*`, `pads_1_to_16_*`, `idle_10s`) logged
  zero reports. Cause unknown. The background session recorder captured input
  fine with the same open/read approach, so most likely the actions happened
  outside the recording windows. Logs kept as raw.
- User didn't want prompts, so `tools/capture_actions.py` was superseded by
  `tools/record_input.py` (unattended, auto burst analysis) and
  `tools/decode_input.py` (hypothesis decoder).
- Session `session_20261130_094655.log`, analysed from t=125 (09:49:00):
  Play = b3.6, encoder pos = b7 low nibble (CW +1), encoder touch = b6.0,
  strip = u16 @10 (0..200), u16 @8 ≈ ms timestamp, pad 1 = idx 12 in 0x02,
  3-byte entries with 12-bit value and a flag nibble (1 onset / 4 held /
  3 release?). See protocol.md 3.1a/3.1b.
- hidapi receives input while NIHardwareService also holds the device.

## 2026-11-30: session 1 cont.: full button + pad map

- Same session log, t=380–417. Pads 1–16 → idx 12..15, 8..11, 4..7, 0..3
  (row-major from top-left). All 16 confirmed.
- 39 button presses, each one bit. 38 names mapped by press order (groups
  B/C/D exact count matches). Group A: 13 names, 12 presses. FIXED VEL
  presumed `b5.0` (only unused bit). PATTERN/SCENE assignment depends on
  where the missed press was. Order-independent test proposed (FIXED VEL ×3,
  PATTERN ×2, SCENE ×1).
- Pad flag nibble is NOT a reliable onset marker: taps on pads with a resting
  non-zero reading (idx 9, 13) start with flag 0. Use thresholds.
- Strip swipes were after the buttons, not where listed. Order-based mapping
  only relies on order within groups.
- decode_input.py now prints button names and pad numbers.
- Count test (t=881–889, FIXED VEL ×3 / PATTERN ×2 / SCENE ×1) gave b4.2 ×3,
  b5.0 ×1 (30 ms hold), b4.7 ×1. So FIXED VEL = b4.2, PATTERN = b5.0,
  SCENE = b4.7. My earlier guess (FIXED VEL = b5.0) was wrong. PATTERN has a
  flaky contact on this unit (missed twice, 30 ms when it did register).
  All 41 input bits are now named. b6.1–b6.7 never seen.

## 2026-11-30: session 1 cont.: Maschine 2 output capture

- `captures/usb-mikro/maschine_open_20261130_100359.mikro.pcap` (USBPcap3, addr 19, 120 s). The
  user said "done" before the 120 s were up, so I waited for the file lock.
- Host → device: only `0x80` (17×) and `0xE0` (39×). No F3/F4, no feature
  writes, even with Maschine 2 running.
- LEDs: full 80-byte state per write. 1–39 = buttons (bit index + 1),
  40–55 = pads (40 + idx), 56–80 = 25 more (strip?). Values look
  colour-indexed (1/10/11, 124/125/127). Encoding is a hypothesis.
- Display: rendered with `tools/render_display.py`. Page format confirmed
  (legible "Sound 1", "Humanize ± 15 %"). Partial writes = dirty rectangles,
  `w × h` bytes used. Polarity (FF = dark?) still open.
- Steps 2/3 essentially done for everything the app needs. Remaining unknowns
  (F3, F4, D0, LED value encoding, polarity) are either not needed or best
  settled by replay.

## 2026-11-30: session 1 cont.: first replay (step 5)

- User asked for clarification on DFU: confirmed we never write to IF1/DFU or
  any flash path. Replay writes only HID output 0x80/0xE0 (volatile LED and
  display state). F3/F4 and feature writes stay forbidden until understood.
- `tools/replay_out.py` (`captures/replay/replay_20261130_101735.log`):
  160 writes, all accepted. User confirmed LEDs and screen responded. **No
  init needed. Works alongside NIHardwareService.** Per-step details not
  reported.
- `tools/echo_demo.py` started (`echo_20261130_102619.log`): input → own
  LED + name on the display, so the user can verify the LED map, polarity and
  pad brightness just by playing. Outputs rate-limited and change-only, input
  on its own thread (the app design pattern).
- Echo demo v1 lagged (pads a bit, strip a lot). Measured: device accepts
  LED writes ~12–16 ms apart and display writes ~37–40 ms apart (NI the
  same), and writes block. v1 redrew the display per input report on the
  input thread. v2 (writer thread, latest-state coalescing, LEDs first,
  per-line dirty redraw) → user: "working".
- Confirmed by echo demo (user reported no mismatch): button LED = bit+1,
  pad LED = 40+idx, strip LEDs 56–80, display bit 0 = lit. LED value/colour
  encoding still HYPOTHESIS.
- Step 5 (replay) done. Next: step 6, the app.

## 2026-11-30: repo hygiene before first commit

- Full-bus USBPcap files (`captures/usb/*.pcapng`) contain traffic from every
  device on the root hub (14 other addresses in the replug capture), which
  could include keystrokes. They're gitignored and kept locally as raw
  evidence. Mikro-only copies with identical bytes and timestamps are
  committed in `captures/usb-mikro/` (`tools/filter_pcap.py`). Doc
  references were repointed.
- `derived/` gitignored. `tools/regen_derived.sh` rebuilds it from committed
  evidence (verified: descriptor from the filtered pcap is byte-identical).
- `captures/hidlogs/idle_ni_service_running_20261130_090555.log`
  gitignored (feature 0xD9 device-unique string). The USB serial (string 3)
  remains in descriptor dumps and pcaps.

## 2026-11-30: step 6, app v0.1

- `app/`: Cargo workspace (core lib + Tauri shell) and React/Tailwind/shadcn UI.
  21 unit tests, including protocol decode from captured hex and engine
  behaviour (thresholds, velocity window, shift-layer release symmetry,
  release_all).
- Headless `mikro-cli` run against the device: connected (serial 000085DB),
  reported missing MIDI port, blanked LEDs/screen on exit.
- Toolchain: latest Tauri needs rustc 1.92. Pinned rust-version 1.89 with
  resolver 3 → Tauri 2.11.6, npm side pinned ~2.11. No global toolchain change.
- MIDI ports on this machine: "Microsoft GS Wavetable Synth" and the user's
  Bome "Maschine Mikro MK3" virtual port. No loopMIDI. Default config reports
  "no MIDI port" until one is chosen.
- Release exe launches (38 MB RSS). UI not yet reviewed by the user.

## 2026-11-30: MIDI loopback dead end, app v0.2 UI

- User reported no MIDI arriving in VCV Rack via the "Maschine Mikro MK3"
  port. PnP shows it is `BOMEBUS\BOMEMIDI\01` (Bome Virtual MIDI 2.1.0.44
  driver). No Bome app installed or running.
- `cargo run --example midi_loop -- Mikro` (app/core/examples/midi_loop.rs):
  opened that port's input and output, sent 3 note on/off pairs, received
  0 messages. The Bome port does not loop back on its own, so it can't carry
  MIDI from this app to a DAW.
- Windows MIDI Service (midisrv 10.0.26100.9818) is in-box and running, with
  loopback and virtual-device transport plugins registered. The SDK runtime
  and tools are not installed: no `Microsoft.Windows.Devices.Midi2.*`
  activatable classes, no `C:\Program Files\Windows MIDI Services`. Creating a
  loopback or an app-owned virtual port needs one of: the MIDI Services SDK
  runtime/tools (no driver), loopMIDI (teVirtualMIDI kernel driver), or Bome
  MIDI Translator. Waiting on the user's choice (CLAUDE.md: ask before installing).
- UI v0.2 after user feedback ("everything just is"): sidebar navigation,
  Overview with a setup checklist and test note, Mapping page with a device
  layout and an inspector (pressing a control on the Mikro selects it),
  Pad feel with a live threshold meter and the last hit plotted on the curve,
  MIDI with loopback guidance, Lights, About with version.
- Edits now apply live and save automatically after 350 ms. The Save/Discard
  bar is gone.
- Key output pauses while the app window has focus (held keys released
  first), so pressing PLAY to select it doesn't type a Space into the UI.
  MIDI keeps flowing.

## 2026-11-30: Maschine functions (v0.3)

- The user added the Mikro MK3 manual (local `.temp/`, gitignored) and asked for
  feature parity "as close as possible, with concessions for MIDI".
- Built in mikro-core:
  - `music.rs`: scales, chords, rates.
  - `session.rs`: groups, patterns, scenes, saved to session.json.
  - `perform.rs`: pad modes, sequencer, note repeat/arp, groups, scenes,
    Control mode, automation, Lock, Variation, Events, SHIFT+pad functions,
    MIDI mode.
  - New 5x7 display font.
- Config v2: an `Action::Maschine` binding type. v1 files are migrated: buttons
  still on their v1 defaults switch to their Maschine function, and user
  changes are kept. Checked on the live config: it now reads `version = 2`.
- MIDI routing is a setting (split / per sound / per group), as the user asked.
- Coverage table: docs/feature-parity.md. 43 unit tests pass.
- MIDI loopback still not set up. The current Windows MIDI Services runtime is
  1.0.14-rc and may need an Insider build (microsoft.github.io/MIDI/get-latest).
  loopMIDI is on winget as `TobiasErichsen.loopMIDI`. The user's config now
  points at Microsoft GS Wavetable Synth, which at least makes sound.

## 2026-11-30: pad colour encoding confirmed

- Ran the LED colour test (Lights page). Pads use value = colour*4 + brightness,
  with 17 colours (0..16); values above 67 show yellow. Brightness steps 0..3
  are dim..bright and never off. Table in protocol.md 3.2.
- The app now colours pads:
  - each group has its own colour (A red ... H magenta, configurable);
  - pitch is coloured by octave: green at no shift, yellow/orange/red going
    up (+1..+3), cyan/blue/violet going down (-1..-3);
  - the step playhead and played notes flash white;
  - SHIFT pads are colour-coded by function family.
- SHIFT+pad: the input recording (session_20261130_153847) shows SHIFT
  (bit 25) held while pads 15/16 report. Replaying it through the engine
  (examples/replay_log.rs) applies the functions correctly. Still unresolved
  live; waiting on what the user sees on screen and in the log.

## 2026-11-30 (release pipeline)

- Added the updater (tauri-plugin-updater 2.12 / process 2.3: the newest that build on Rust 1.89; the npm packages are pinned to the same minor or `tauri build` refuses), changesets, and a release workflow on `master` modelled on mod-patcher. Local signed build produced the NSIS installer and its `.sig`.
- Setting the `TAURI_SIGNING_PRIVATE_KEY` repo secret from this session was blocked by the permission classifier; it has to be set by hand before the first release.
- `changeset init` is interactive (and hangs non-interactively); the config was written by hand.
