# mikro-mk3

## 0.2.0

### Minor Changes

- 47e4e12: Reworked the app around how it is used: a sidebar with Overview, Mapping, Pad feel, MIDI and Lights pages, an About page with the version, and setup steps with a test note on the Overview page.
- 47e4e12: Settings save automatically as you edit them; no Save button.
- 47e4e12: Key output pauses while the app window has focus, so a key binding can't type into the app itself.
- 47e4e12: The MIDI page explains how to get MIDI into another app with a loopback port (loopMIDI).

## 0.1.0

### Minor Changes

- b592184: `mikro-core`: opens the Mikro MK3 in native mode over HID with no NI software running, decodes 40 buttons, encoder, touch strip and 16 pressure pads, drives the button/pad/strip LEDs and the 128x32 screen, and sends MIDI and key output. Copes with unplug/replug and warns when NI software holds the device.
- b592184: Pads send MIDI notes with a configurable note map, on/off thresholds with hysteresis, a velocity curve and optional polyphonic aftertouch. The touch strip sends pitch bend or a CC; the encoder sends a relative CC or bindings.
- b592184: Every button can be bound to a key combo (held while held), a MIDI CC or a MIDI note, with a SHIFT layer. Bindings live in `%APPDATA%\mikro-mk3\config.toml` and reload when the file changes.
- b26bcdf: Tauri app with a live view of the device and editors for pads, controls and settings.
- 5be1fff: Protocol write-up (`docs/protocol.md`): USB descriptors, input reports 0x01/0x02, LED report 0x80 and display report 0xE0, with captures as evidence.
