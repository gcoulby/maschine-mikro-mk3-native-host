# Mikro MK3 app

Standalone Windows app for the Maschine Mikro MK3 in native mode. It talks to
the hardware directly over HID (protocol: `../docs/protocol.md`) and needs no
NI software running. NIHardwareService can stay installed; it does not get in
the way. Maschine 2 / Controller Editor do (they overwrite LEDs and the
screen), and the app warns while they run.

## What it does

| Hardware | Output |
|---|---|
| 16 pads | MIDI notes, configurable note map, threshold with hysteresis, velocity curve, optional poly aftertouch |
| Touch strip | Pitch bend (springs back) or a CC |
| Encoder | Relative CC (64 ± n) or key/MIDI bindings per detent |
| 40 buttons + encoder push | Key combos (held while held), MIDI CC or MIDI note, with a SHIFT layer |
| LEDs / screen | Pads light with velocity, bound buttons dim, pressed bright, strip shows position. Screen shows the last action and MIDI status |

Defaults: pads → notes 36–51 on channel 1, every button → momentary CC (20 + bit
index) for MIDI learn, PLAY → Space, LEFT/RIGHT → arrows, SHIFT+LEFT/RIGHT →
undo/redo, strip → pitch bend, encoder → relative CC 14.

## MIDI port

The app sends to an existing MIDI output port chosen by name (Settings tab).
Create a virtual port with loopMIDI, Bome, or a Windows MIDI Services loopback,
and select that same port as an input in your DAW. The backend sits behind the
`MidiOut` trait (`core/src/midi.rs`), so creating a virtual port natively with
the Windows MIDI Services SDK can be added later.

## Config

`%APPDATA%\mikro-mk3\config.toml`. Edit it in the UI or by hand: the app
reloads it when it changes. A broken file is reported and the last good config
stays active.

## Build and run

Needs Rust ≥ 1.89 (MSVC), Node 20+, pnpm.

```
pnpm install
pnpm tauri dev                  # dev window with hot reload
pnpm tauri build --no-bundle    # target/release/mikro-app.exe
pnpm tauri build                # + NSIS installer
cargo test -p mikro-core        # protocol + engine tests
cargo run -p mikro-core --bin mikro-cli -- --ports   # list MIDI outputs
cargo run -p mikro-core --bin mikro-cli               # headless, prints actions
```

The workspace pins `rust-version = "1.89"` with Cargo's resolver 3, which is why
Tauri resolves to 2.11.x. Keep `@tauri-apps/api` / `@tauri-apps/cli` on the
same minor version.

## Layout

```
core/        mikro-core: protocol.rs (report decode/encode), device.rs (HID,
             reconnect, coalescing writer), engine.rs (mapping, pure logic),
             config.rs, midi.rs, keys.rs (SendInput), procs.rs, runtime.rs
src-tauri/   Tauri shell: commands + "mikro" event channel
src/         React + Tailwind + shadcn UI
```

Threads: device reader → channel → engine thread (MIDI and keys sent
immediately) → desired LED/screen state → writer thread. The Mikro only
accepts an LED write every ~16 ms and a screen write every ~40 ms
(protocol.md 3.3), so the writer always sends the latest state and never queues.

## Known limits

- LED colour/brightness encoding is not fully decoded (protocol.md 3.2). LED
  values are raw and tunable under Settings.
- Only output reports 0x80 (LEDs) and 0xE0 (screen) are ever sent. The
  firmware-update interface and unknown reports are never touched.
- No telemetry, no network access.
