# mikro-mk3

## 0.3.1

### Patch Changes

- fa260e3: New Help page: links into the online manual, a SHIFT + pads reference, common fixes, release notes and a link to report a problem.

## 0.3.0

### Minor Changes

- 10cdb1d: macOS build (Apple silicon and Intel, macOS 11+), released alongside Windows. Not yet tested on a Mac; key shortcuts are Windows-only for now.
- bcf7cfb: Maschine performance layer: Pad, Keyboard, Chords and Step modes, a 16-step sequencer with recording, count-in, quantize and undo/redo, 8 groups with 16 patterns each, scenes, mute/solo, note repeat and arpeggiator, Control mode, AUTO automation, LOCK snapshots, variation, and MIDI clock out. Buttons default to their Maschine function (◆ in Mapping) and can still be rebound.
- bcf7cfb: Pads are coloured by group, and change colour with transpose (green = no transpose, towards red going up, towards violet going down). The pad LED colour encoding is confirmed and a colour test is on the Lights page.
- bcf7cfb: MIDI routing is a setting: split (pads on the group channel, keys and chords on the group keys channel), one channel per sound, or one channel per group.
- bcf7cfb: SHIFT + pads do what the pad labels say: undo, redo, quantize, nudge, clear, copy, paste, semitone and octave up/down. Holding SHIFT shows the legend on the screen and each result is shown and logged.
- bcf7cfb: Step mode: tap a pad to add a step and select it, then turn the encoder to change its note on the screen. LEFT/RIGHT switch to velocity, position and length. Tuned drum steps stay on the drum channel.
- 192255b: Step mode: a step lights in its group colour the moment you add it. New Note edit option (Perform page, or the STEP NOTE EDIT page on the encoder): turn it off and tapping a pad only adds or removes a step.
- bcf7cfb: Checks GitHub for a new release on start (and from About). Updates are signed and install with one click.

### Patch Changes

- bcf7cfb: Mapping page pads show the note they play now (transpose and mode included). Fixed garbled symbols on the Lights page.
- bcf7cfb: The screen shows a metronome icon when the metronome is on, and TAP only blinks while it is on.
- bcf7cfb: Pad mode only lights pads that are selected, have events, or are playing.
- 35272ae: Pad mode: only the selected pad stays lit. Pads with notes in the pattern light when the sequencer plays them, instead of staying dimly lit.
- bcf7cfb: Root pnpm scripts: `pnpm setup`, `pnpm dev`, `pnpm build`, `pnpm installer`, `pnpm test`.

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
