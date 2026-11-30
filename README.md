# Mikro MK3 Host

> **This app is made with AI. If you disagree with AI use, do not download it.**
>
> **The Mikro's firmware is never touched.** The app only sends the two messages that set the lights and draw the screen, the same ones Native Instruments' own software sends. It never writes to firmware, flash or the bootloader, and it does not change the device in any way. Unplug it and it behaves exactly as before.

A standalone Windows (and, new and untested, macOS) app that drives the Native Instruments **Maschine Mikro MK3** in its native mode, with no NI software running, and turns it into a MIDI controller that feels like Maschine in any DAW, VCV Rack or synth.

You get the pads, step sequencer, chords, groups, scenes, note repeat, screen and coloured LEDs you'd have in Maschine. The difference is that it plays whatever is listening on a MIDI port instead of Maschine's sampler.

It is also a reverse-engineering project. [`docs/protocol.md`](docs/protocol.md) documents how the Mikro MK3 talks to its host. Every claim there is backed by a USB capture, a replay log or a test, and anything still unproven is marked **HYPOTHESIS**.

> Not affiliated with or endorsed by Native Instruments. Maschine is a trademark of Native Instruments GmbH. This project only talks to hardware you own. It does not touch NI licensing, activation or firmware.

![Perform page: transport, step grid, the device screen mirror and pad modes](docs/screenshots/perform.png)

## What it does

- **Maschine workflow over MIDI.** Pad, Keyboard, Chords and Step modes. A sequencer with recording, count-in, quantize and undo/redo. 8 groups × 16 patterns, scenes, mute/solo, note repeat and an arpeggiator, a Control mode for CCs, automation and variation. SHIFT + pad does what the pad labels say (undo, redo, copy, paste, quantize, octave and so on). The full feature list, and what had to change for MIDI, is in [`docs/feature-parity.md`](docs/feature-parity.md).
- **Screen and lights.** The 128×32 screen shows what you're editing. Pads are coloured by group and change colour as you transpose. Buttons light up for their state.
- **MIDI out.** Notes with a velocity curve you can tune, aftertouch, pitch bend and CCs from the touch strip, and MIDI clock and start/stop. Channel routing is a setting: split drums and keys, one channel per pad, or one per group.
- **Key shortcuts.** Any button (with a SHIFT layer) can send a key combo, a CC or a note instead of its Maschine function.
- **Copes with real use.** Handles unplugging and replugging the controller, and tells you if NI software is holding the device. Settings and your session save automatically.

## Install

1. Download from [Releases](../../releases/latest): the `-setup.exe` on Windows, or the `.dmg` on macOS 11+ (not notarized: right-click › Open the first time; key shortcuts are Windows-only for now).
2. Close Maschine 2 and Controller Editor. If they're running, they overwrite the lights and screen. NIHardwareService can stay installed.
3. Get a virtual MIDI port so other apps can hear it. On Windows, install [loopMIDI](https://www.tobias-erichsen.de/software/loopmidi.html) and add a port. On macOS, turn on the IAC Driver in Audio MIDI Setup.
4. In the app, open **MIDI** and pick that port. Then select the same port as a MIDI input in your DAW or VCV Rack.

The app checks GitHub for a new release when it starts, and also when you press **About → Check for updates**. Updates are signed and install with one click. That check is the app's only network connection, and there is no telemetry.

## Using it

The full manual, with a clickable map of every control, is at **[gcoulby.github.io/maschine-mikro-mk3-native-host](https://gcoulby.github.io/maschine-mikro-mk3-native-host/)** (source in `site/`).


The **Overview** page walks through setup and sends a test note. **Perform** mirrors the device: transport, step grid, the screen, groups and scenes. You can drive everything from either the hardware or the window. **Mapping** shows every control and lets you rebind it. **Pad feel** tunes the velocity curve. **Lights** sets the colours.

Settings are a plain TOML file at `%APPDATA%\mikro-mk3\config.toml`. You can edit it by hand, and the app reloads it when you save. The sequencer session (patterns, scenes, groups) is in `session.json` next to it.

| | |
|---|---|
| ![Step mode](docs/screenshots/perform-step.png) | ![Mapping](docs/screenshots/mapping.png) |
| Step mode: tap a step, turn the encoder to set its note | Mapping: every control, its Maschine function or your binding |

Screenshots are made with `node tools/screenshots.mjs`, which renders the real UI with demo state from the engine.

## Build from source

Needs Windows, Rust 1.89 or newer (MSVC), Node 20 or newer, and pnpm.

```sh
pnpm setup        # install the app's packages
pnpm dev          # run with hot reload
pnpm test         # protocol and engine tests
pnpm installer    # build the NSIS installer into app/target/release/bundle/
```

## Repository

| Path | What |
|---|---|
| `docs/protocol.md` | The protocol: descriptors, input/output reports, LED and display formats, timing, with evidence |
| `docs/findings-log.md` | Dated research notes, dead ends included |
| `docs/feature-parity.md` | Maschine features and how each maps to MIDI |
| `captures/` | Raw evidence: USB descriptors, Mikro-only USB captures, HID input logs, replay logs |
| `tools/` | Python capture/decode/replay scripts, release helpers |
| `app/core/` | `mikro-core` (Rust): device I/O, protocol, mapping engine, Maschine performance layer, MIDI and key output |
| `app/src-tauri/`, `app/src/` | The Tauri shell and the React UI |

The app only ever sends the LED report (`0x80`) and the display report (`0xE0`). It never writes to firmware, flash or DFU.

## Releases

Releases are automatic, for Windows and macOS. Each change carries a [changeset](.changeset/README.md). Every push to `master` turns the pending changesets into a version bump and a [CHANGELOG](CHANGELOG.md) entry, then builds a signed installer and publishes it as a GitHub release.

## Licence

MIT.
