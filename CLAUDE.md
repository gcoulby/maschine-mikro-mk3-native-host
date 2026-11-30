# CLAUDE.md

## Project

Reverse engineer how the Native Instruments Maschine Mikro MK3 talks to its driver in normal (native) mode, then build a standalone Windows app that replaces the NI stack for this one device.

The app will:

1. Open the Mikro MK3 in native mode. Not the MIDI-mapped mode.
2. Decode pads, buttons, encoder, touch strip and anything else it reports.
3. Send anything that maps cleanly to MIDI (pads, notes, CC, pitch bend) out through a virtual MIDI port.
4. Let the user bind everything else (transport, mode buttons, shift combos, etc.) to keyboard shortcuts.
5. Drive the LEDs and display from the host so the device feels alive.

The protocol write-up is the main deliverable. The app comes second and is built on top of it.

## Working rules

- The protocol document (`docs/protocol.md`) is the source of truth. Every claim in it needs evidence: a capture file, an offset, a screenshot, or a disassembly address. If something is a guess, label it `HYPOTHESIS` until a test confirms it.
- Never state a byte layout from memory as fact. What I "remember" about NI devices is a lead to test, not a finding.
- Change one thing at a time when probing the device. Log what was sent and what came back.
- Keep raw captures in `captures/` and never edit them. Derived data goes elsewhere.
- Do not write to anything that looks like firmware, flash, bootloader or DFU. If an endpoint or report is unknown, only read from it until we know what it does. A bricked controller ends the project.
- Do not commit or redistribute NI binaries, drivers, installers or extracted resources. Reference them by path and hash only. Keep them in `vendor-local/`, which is gitignored.
- Ask before installing or swapping any driver (for example with Zadig or WinUSB). That can break the NI software on this machine and needs a rollback plan written down first.
- Ask before running anything that needs admin rights.
- Scope is interoperability with hardware I own. Do not touch NI licensing, activation, or copy protection, and do not work around them.

## Known starting points (verify all of these)

- USB vendor ID for Native Instruments is `0x17CC`. The Mikro MK3 product ID is believed to be `0x1700`. Confirm with `lsusb`-style enumeration before relying on it.
- NI controllers of this generation are believed to expose a HID interface for input and LED output, and possibly a separate bulk endpoint for display data. The Mikro MK3 has a small screen, so check for this.
- In MIDI mode the device presents as class-compliant USB MIDI. In native mode it is driven by NI's driver and Controller Editor. Working out what switches the device between the two, and what the host has to send to stay in native mode, is the first open question.
- Existing open source work on Maschine MK2/MK3 and other NI devices exists. Read it for ideas and cross-check against our own captures. Do not copy code without checking the licence.

## Method

Work in this order. Do not skip ahead.

1. **Enumerate.** Dump the full USB descriptor tree in both modes: interfaces, endpoints, HID report descriptors, string descriptors. Save to `captures/descriptors/`.
2. **Capture.** Use Wireshark with USBPcap on Windows while the official NI software runs. Record separate sessions for: plug-in and handshake, idle, each pad, each button, encoder turn and press, touch strip, LED changes, display updates, mode switch. One action per capture, named clearly (`pad01_press_soft.pcapng`).
3. **Decode.** Write small scripts in `tools/` that parse captures into readable events. Build up the protocol doc report by report.
4. **Static analysis.** Use Ghidra on the NI driver and Controller Editor binaries (local copies only) to confirm report layouts, init sequences and anything the captures leave unclear. Record function addresses and what they do.
5. **Replay.** Talk to the device directly from a script with no NI software running. Reproduce the init sequence, read input, light an LED. This proves the protocol doc is right.
6. **Build the app.** Only once replay works reliably.

## Tooling

Defaults, change if something better fits:

- Capture: Wireshark + USBPcap. Also `API Monitor` or Frida to see what the NI driver calls, if USB captures are not enough.
- Disassembly: Ghidra.
- Exploration scripts: Python with `hidapi` and `pyusb` / `libusb`.
- App: Rust (`hidapi` or `rusb` for the device, `midir` for MIDI, `windows` crate with `SendInput` for key output).

* Use Tauri for UI, with react, typescript, tailwind, shadcn for the UI, make the UI look well put together, but not overly UI style.

- Virtual MIDI: Windows MIDI Services if available on the target machine, otherwise loopMIDI as a fallback. Keep the MIDI output behind a trait or interface so the backend can change.
- Network access for installs may be off in some sessions. If a package is missing, say so and use what is installed rather than guessing.

## Repo layout

```
CLAUDE.md
docs/
  protocol.md          # the protocol, with evidence links
  findings-log.md      # dated notes, dead ends included
  modes.md             # native vs MIDI mode, how switching works
captures/              # raw .pcapng files, never edited
  descriptors/
tools/                 # decoders, replay scripts, helpers
app/                   # the Windows app
vendor-local/          # NI binaries, gitignored, never committed
```

## Protocol doc format

For each report or message, record:

- Direction (device to host, or host to device) and interface/endpoint
- Report ID and total length
- Byte-by-byte layout, with confidence (`CONFIRMED` / `HYPOTHESIS`)
- Example hex from a capture, with the capture filename
- Any timing, ordering, or handshake requirements

## App design notes

- Input handling must not block. Read on its own thread, push events through a channel.
- Pad velocity and pressure need a configurable curve. The raw range will not feel right as-is.
- Key bindings live in a plain config file (TOML or JSON) the user can edit. Support shift layers, since the Mikro has few buttons.
- The app must cope with the device being unplugged and replugged, and with the NI software already holding the device. Detect that and tell the user plainly instead of failing silently.
- LED and display output should be rate-limited and batched.
- No telemetry. The only network call is the updater checking the latest GitHub release (`latest.json`). Add no others.

## How to work with me

- Be direct. If an approach looks wrong, say so and say why.
- When a capture is ambiguous, list the possible readings and suggest the cheapest test that separates them.
- Show hex with offsets. Do not describe bytes in prose when a table is clearer.
- Keep commits small and named after what was learned or built.
- Update `docs/findings-log.md` at the end of each session, including failed attempts.

## Making changes and releasing

`master` is the release branch: every push to it can publish a release that installed copies offer as an update. Work like this:

1. **Branch** for anything non-trivial (`git switch -c <topic>`). Commit small, named after what was learned or built.
2. **Test before committing:** `pnpm test` (core tests), plus `pnpm -C app build` if the UI changed. For device-facing changes, say what was and wasn't checked on hardware.
3. **Add a changeset** for anything a user would notice. Write a file in `.changeset/` (any name, `.md`). Don't run `pnpm changeset`, it prompts:
   ```md
   ---
   "mikro-mk3": minor
   ---

   One or two sentences, written for users: what changed and how to use it.
   ```
   `patch` = fixes and small tweaks, `minor` = new features, `major` = breaking changes to config/session files. One changeset per user-visible change; several per commit is fine. Docs-, captures- and research-only changes need none.
4. **Don't bump versions or edit `CHANGELOG.md` by hand.** CI does it: on push to `master`, `.github/workflows/release.yml` runs `pnpm run version` (changesets → version + CHANGELOG, then `tools/sync-version.mjs` copies the version into `app/package.json`, `app/src-tauri/tauri.conf.json` and `app/Cargo.toml`), commits that back, and builds, signs and publishes `v<version>` with `latest.json`.
5. **Push or merge to `master` only when the user asks.** That is a public release.

Release plumbing, so it isn't broken by accident:

- Updater signing key: `~/.tauri/mikro-mk3.key` (no password), public key in `tauri.conf.json` → `plugins.updater.pubkey`. The private key is the repo secret `TAURI_SIGNING_PRIVATE_KEY`. Never commit it. Losing it means installed copies can't update.
- Tauri plugin versions must match on both sides: the npm `@tauri-apps/plugin-*` major.minor must equal the Rust `tauri-plugin-*` crate, which Rust 1.89 caps (`tauri build` fails on a mismatch).
- `.github/workflows/ci.yml` runs the build and tests on pull requests.
- The user manual is a VitePress site in `site/` (`pnpm -C site dev`), published to GitHub Pages by `.github/workflows/pages.yml` on pushes that touch `site/` or `docs/screenshots/`. When a user-visible feature changes, update the matching page in `site/guide/` in the same change. Screenshots come from `node tools/screenshots.mjs`.
- The release workflow does nothing until the `TAURI_SIGNING_PRIVATE_KEY` secret is set.

