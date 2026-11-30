# Feature parity with Maschine (Mikro MK3)

The source is the *Maschine Mikro MK3 Manual* (English, 06-12-23), kept locally in `.temp/` and gitignored. Section names below refer to that manual. Maschine plays samples and plug-ins; this app has only MIDI. A "sound" is therefore a MIDI channel and note (see **Routing**), and features that need audio, the browser or plug-in hosting have no equivalent.

Status values:

- **done**: built.
- **adapted**: built, but changed to fit MIDI.
- **n/a**: no MIDI equivalent; the button shows a message, or can be bound to a key or CC.

## Pad input modes (Pad Section)

| Manual | Status | Notes |
|---|---|---|
| PAD MODE: each pad is a sound | done | Notes from the Pads note map. SHIFT+13–16 transposes. |
| KEYBOARD: selected sound, chromatic or in a scale from the root | adapted | Pitched notes go to the group keys channel (split routing) or to the selected pad's channel (per-sound routing). |
| CHORDS: Harmonizer (scale chords) and Chord Set (pads 1–12) | done | Harmonizer types follow the manual's tables. The chord sets are our own, not NI's Major/Minor 1–8. Position −4…+4 and Auto. |
| STEP: 16 steps of the selected sound with a running light | done | Pages via encoder. FOLLOW turns pages with the playhead. Holding a step plus the encoder edits velocity; with SWING it edits position, with TEMPO it tunes. |
| FIXED VEL / SHIFT+FIXED VEL (16 velocities) | done | |
| Scales: root and type | adapted | 22 common scales, not NI's full list of banks. |

## Mode buttons (left column)

| Manual | Status | Notes |
|---|---|---|
| MUTE / SOLO (+ pads, + GROUP for groups) | done | Tap to latch, hold for momentary. Applies to sequencer playback. |
| SELECT + pad | done | Selects a sound without playing it. |
| DUPLICATE (sound to sound; in Pattern/Scene mode copies there) / SHIFT = double pattern | done | |
| VARIATION: Humanize and Random | adapted | Our own algorithms. LEFT/RIGHT chooses which; tap a pad to apply. SHIFT (Navigate) is n/a. |
| EVENTS: edit position, tune, velocity and length of a sound's notes | done | Pads pick the sound; LEFT/RIGHT picks the parameter. |
| PATTERN: 16 patterns per group, ERASE / DUPLICATE + pad | done | |
| SCENE: scenes store which pattern each group plays | adapted | No Song view (SHIFT+SCENE is n/a). |

## Transport (Transport Section)

| Manual | Status | Notes |
|---|---|---|
| PLAY, STOP, RESTART | done | Sends MIDI Start/Stop/Continue and 24 ppqn clock (configurable). SHIFT+RESTART (loop) is n/a: patterns always loop. |
| REC, SHIFT+REC count-in, hold REC for pattern length | done | Recording quantizes to the step grid (configurable). |
| ERASE + pad, ERASE + encoder (automation), SHIFT+ERASE | done | |
| TAP tempo, SHIFT+TAP metronome | adapted | The metronome is MIDI notes on a configurable channel. |
| FOLLOW, SHIFT+FOLLOW (grid) | done | |
| SHIFT + pads 1–16 | done | 1/3 undo, 2/4 redo, 5 quantize, 6 quantize 50%, 7/8 nudge, 9 clear, 10 clear automation, 11 copy, 12 paste, 13/14 semitone, 15/16 octave. |

## Performance Section

| Manual | Status | Notes |
|---|---|---|
| PITCH / MOD / PERFORM / NOTES strip modes | adapted | PERFORM sends a CC (no Perform FX). NOTES strums pad notes or chord tones. |
| GROUP + pads 9–16 (groups A–H), SHIFT+GROUP (Step mode) | adapted | 8 groups, each with its own patterns and MIDI channel; all play together. |
| AUTO: record modulation | adapted | Records strip, Control-mode and volume CCs while AUTO is held or REC is on. |
| LOCK: snapshot and recall | adapted | Covers Control-mode values, strip MOD/PERFORM and volume. SHIFT+LOCK forgets the snapshot. |
| NOTE REPEAT (pad mode) / Arp (keyboard/chords), SHIFT = latch | done | Rates from 1/4 to 1/32T. Arp: up, down, up-down, as played, chord, random. Velocity is fixed vel or 100; not pressure-driven yet. |

## Edit and browser sections

| Manual | Status | Notes |
|---|---|---|
| Encoder + arrows edit the parameter on screen | done | |
| VOLUME / SWING / TEMPO quick edit | adapted | Volume sends CC 7. |
| PLUG-IN (Control mode), SHIFT = Macro | adapted | 8 CCs per bank (configurable), paged with the arrows. |
| SAMPLING | n/a | Bindable. |
| MASCHINE (projects), FAVORITES, BROWSER | n/a | Bindable to keys or CC. SHIFT+MASCHINE toggles MIDI mode (plain notes and CC), as on the hardware. |

## Known gaps

- LED colours: the value encoding is still a HYPOTHESIS (protocol.md §3.2), so pads only use brightness levels.
- Note repeat ignores pad pressure; the manual describes pressure-driven velocity.
- Group banks beyond 8 are not built, and nor are choke or link groups.
