# Sequencer

The sequencer runs inside the app and sends notes, MIDI clock and start/stop, so your DAW can follow its tempo.

## Transport

| Control | Does |
|---|---|
| <kbd>PLAY</kbd> | Start or stop |
| <kbd>STOP</kbd> | Stop and go back to the start |
| <kbd>RESTART</kbd> | Restart the pattern from the top |
| <kbd>REC</kbd> | Record what you play, quantised to the step grid. Starts playback if stopped. |
| <kbd>SHIFT</kbd>+<kbd>REC</kbd> | Record with a one-bar count-in |
| Hold <kbd>REC</kbd> + encoder | Pattern length, 1–8 bars |
| <kbd>TAP</kbd> | Tap the tempo |
| <kbd>SHIFT</kbd>+<kbd>TAP</kbd> | Metronome on/off (the screen shows a metronome icon) |

## Step editing

In Step mode the 16 pads are 16 steps of the selected sound, with a white running light for the playhead.

1. Tap a pad to add a step. It lights in the group colour straight away.
2. With **Note edit** on, the new step is selected: turn the encoder to change its note. The screen shows it, for example **D#1 · STEP 10 NOTE**.
3. <kbd>▶</kbd> switches the encoder to velocity, then position (nudge off the grid), then length.
4. Tap the step again to remove it, or press <kbd>STEP</kbd> to stop editing.

Turn **Note edit** off (Perform page, or the STEP NOTE EDIT setting on the encoder) and tapping just adds and removes steps. Hold several steps and turn to edit them together. <kbd>FOLLOW</kbd> makes the step pages follow the playhead.

![Step mode: the screen shows the note being edited](../../docs/screenshots/perform-step.png)

## Patterns, groups and scenes

- **8 groups** (A–H), each with **16 patterns** and its own MIDI channels. All groups play together. Hold <kbd>GROUP</kbd> and press pads 9–16 to pick one.
- <kbd>PATTERN</kbd>, then a pad, picks a pattern. With <kbd>ERASE</kbd>: clear it. With <kbd>DUPLICATE</kbd>: copy the current pattern there.
- <kbd>SCENE</kbd> stores which pattern every group plays: tap an empty pad to store, a lit one to recall.

## Mute, solo and select

<kbd>MUTE</kbd> and <kbd>SOLO</kbd> with pads mute or solo sounds; with <kbd>GROUP</kbd> held, whole groups. Tap to latch, hold for momentary. Hold <kbd>SELECT</kbd> and tap a pad to select a sound without playing it.

## Erase, duplicate, events and variation

- Hold <kbd>ERASE</kbd> and tap a pad to remove that sound’s notes.
- <kbd>DUPLICATE</kbd>, then two pads, copies one sound’s notes to another. <kbd>SHIFT</kbd>+<kbd>DUPLICATE</kbd> doubles the pattern.
- <kbd>EVENTS</kbd>, then a pad: the encoder moves, tunes, re-velocities or lengthens all of that sound’s notes.
- <kbd>VARIATION</kbd>, then a pad: Humanize (timing and velocity) or Random (new hits), chosen with <kbd>◀</kbd> <kbd>▶</kbd>.

![The full Perform page: groups, scenes, control mode and variation](../../docs/screenshots/perform-full.png)
