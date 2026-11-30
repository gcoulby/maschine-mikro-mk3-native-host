# Mikro MK3 Host: walkthrough video script

Long-form YouTube video: what the app is, setup, every screen, and how it works.

Slides: https://claude.ai/artifact/G8DxUvJ129RqeR9G77zxzQ (private until shared). Screenshots: `docs/screenshots/` (regenerate with `node tools/screenshots.mjs`).

Lines in [brackets] are shots to film, not words to say.

About 2012 spoken words, roughly 13.4 minutes at a relaxed pace.

## 1. The Maschine Mikro MK3, without Maschine

[Cold open: 5 seconds of playing a beat on the Mikro with the pads lit, VCV Rack visible on screen.]

This is a Maschine Mikro MK3. Normally it only really works with Native Instruments’ own software. I wanted it in VCV Rack, in my DAW, anywhere, and I wanted it to still feel like Maschine: the step sequencer, the chords, the screen, the coloured pads.

So I reverse engineered how it talks to the computer and built a small app that drives it directly. In this video I’ll show you everything it does, how to set it up, and a bit about how it works underneath.

## 2. This video is AI generated

Before we go any further, a quick heads up. This video is AI generated. If you have a problem with that, this is the point to stop watching, no hard feelings. If you're happy to carry on, let's get into it.

## 3. Great hardware, one piece of software

Here’s the problem. The Mikro is lovely hardware: sixteen pressure-sensitive pads, a screen, a touch strip, an encoder, about forty buttons. But almost all of that only comes alive inside Maschine.

It does have a MIDI mode, but in MIDI mode it’s basically a box of notes and CCs. You lose the step sequencer, the chord modes, the screen telling you what’s going on. You lose the workflow, which is the whole reason you buy one.

I wanted that workflow driving VCV Rack, my DAW, my hardware synths. So that’s what this app does.

## 4. A layer that brings the Maschine feel to any app

So what is it? It’s a small Windows app that opens the Mikro in its native mode, the same way Native Instruments’ own software does, but without any NI software running and without swapping drivers.

On top of that it rebuilds the Maschine workflow: the four pad modes, a sequencer with groups, patterns and scenes, note repeat and an arpeggiator. The screen and the pad lights behave the way you’d expect.

Everything comes out as MIDI: notes, CCs, pitch bend and MIDI clock. So anything that takes MIDI can be on the other end. And any button can send a keyboard shortcut instead, if you’d rather use it to drive your DAW.

One thing worth saying up front: the firmware on the Mikro stays intact. Nothing gets flashed or modified, so you can close the app and go straight back to Maschine.

## 5. Four steps

Setup takes a couple of minutes. Grab the installer from the GitHub releases page, link in the description, and run it.

Close Maschine and Controller Editor if they’re open, because they’ll fight the app for the lights and the screen. The NI background service can stay installed; it doesn’t get in the way.

Windows doesn’t come with a virtual MIDI cable, so install loopMIDI, which is free, and add a port. Then in the app, on the MIDI page, pick that port. In your DAW or VCV Rack, pick the same port as a MIDI input.

The Overview page walks you through all of this. Each step goes green when it’s done, and the last one has a Test note button. Press it and you should see the MIDI light blink in your DAW. On the right there’s an activity log, which shows what each button press did.

[Show: pressing Test note, VCV’s MIDI-CV module lighting up.]

## 6. The hardware, mirrored

The Perform page is where the Maschine side lives, and everything on it is also on the hardware.

At the top is the transport: play, stop, record, restart, tempo, swing and the metronome. When you press play, the app sends MIDI clock and start and stop, so your DAW or VCV can follow its tempo.

Top right is a live mirror of the Mikro’s screen, so you can see exactly what the hardware is showing. Here it’s in Pads mode, at pad transpose zero, group A pattern 1, with the metronome icon and the tempo.

The big grid is the current pattern: sixteen rows for the sixteen pads, a column per step, and the orange playhead running across. You can click steps here, or play them in from the pads. Let’s look at the pad modes.

## 7. Pads, Keyboard, Chords

There are four pad modes, on the four buttons above the pads, just like Maschine.

Pads mode is the drum kit: each pad is its own sound and sends its own note.

Keyboard mode takes the sound you selected and plays it across all sixteen pads, chromatically or locked to a scale. You set the root note and the scale with the encoder, and the screen shows them. Hold SHIFT and press the top-right pads to jump octaves.

Chords mode puts a chord on every pad. In Harmonizer mode the chords follow the scale, so everything you play fits together. In Chord Set mode you get progressions laid out across the pads. There’s inversion and auto-voicing too, so chords move smoothly from one to the next.

[Show: playing chords into a VCV poly synth.]

Keyboard and chord notes go out on their own channel by default, separate from the drums, so you can point them at a different instrument.

## 8. A step sequencer on the pads

Step mode is my favourite. The sixteen pads become sixteen steps of the selected sound, with a running light showing the playhead.

Tap a pad and that step is added and lights up in the group’s colour. Then turn the encoder and you’re changing that step’s note. You can see it on the screen here: D sharp 1, step 10, note. Press RIGHT and the encoder edits velocity instead, then position, so you can nudge it off the grid, then length.

If you just want to bash steps in quickly without selecting them, turn Note edit off. It’s on this page, or on the encoder pages on the hardware. Then a tap only adds or removes a step.

Patterns can be up to eight bars long. The encoder pages through them, and FOLLOW makes the pads follow the playhead. You can also hold REC and turn the encoder to set the pattern length, and record live with a count-in. Everything you record gets quantised to the grid.

[Show: building a beat in step mode, then tuning one step.]

## 9. What the pad labels say

The Mikro has little labels under each pad, and those are the SHIFT functions. They work here too.

Hold SHIFT and the screen shows you the list. Pads one to four are undo and redo, five to eight quantise and nudge, nine to twelve clear, copy and paste, and the top row moves the pads up and down by a semitone or an octave.

Whatever you do, the screen tells you: plus twelve, pad transpose, or undo. The pads change colour as you transpose. Green is where you started, and they move towards red as you go up and towards violet as you go down. So you can always tell where you are without looking at the computer.

[Show: SHIFT + pad 16 twice, pads going from green to orange.]

## 10. Build a whole track

Scroll down and you get the bigger picture. There are eight groups, A to H, and each one is like its own instrument, with sixteen patterns and its own MIDI channel. So group A might be drums, B a bass line, C chords, all playing at once. Hold GROUP on the hardware and tap a pad to switch.

Scenes store which pattern every group is playing, so you can jump from verse to chorus with one pad. There’s mute and solo per group and per sound.

Control mode, on the PLUG-IN button, turns the encoder into eight CC knobs plus eight macros, for filter cutoff or whatever you map them to. Hold AUTO while it’s playing and your knob moves are recorded into the pattern.

And Variation humanises a sound’s timing and velocity, or fills it with random hits, which is great for hi-hats.

## 11. Every control, your way

The Mapping page is a map of the whole controller. Every button shows what it does. The little diamond means it’s doing its Maschine job.

Click any control, or just press it on the Mikro, and the panel on the right lets you change it. A button can send a keyboard shortcut, held for as long as you hold the button, or a MIDI CC or a note. There’s a separate SHIFT layer, so SHIFT plus a button can do something else again.

For pads you set the note each one sends. The labels show what the pad plays right now, including any transpose. There are quick buttons to fill all sixteen chromatically or shift them by an octave.

One nice detail: while this window is in front, key shortcuts are paused, so you can’t accidentally type into the app while you’re setting it up.

## 12. Tune how hard is hard

The pads report raw pressure, and raw pressure doesn’t feel right out of the box. Pad feel is where you fix that.

You get a velocity curve, so you can make soft playing more expressive or make it easier to hit full velocity. You can set the minimum and maximum velocity, and the thresholds for when a hit starts and stops. Hit a pad and you’ll see the reading live, so you can dial it in to how you play.

You can also turn on polyphonic aftertouch, so pressing harder on a held pad sends pressure, which is great for modulation in VCV.

## 13. Routing that fits your setup

The MIDI page is where you pick the output port and decide how channels work.

The default is split routing. Each group’s drums go out on one channel, channels one to eight for groups A to H, and its keyboard and chord notes go out on a second channel, nine to sixteen. That means drums and melody can go to different instruments without any setup.

If you’d rather, you can give each pad its own channel, which is handy for VCV where each pad might trigger a different module, or put everything from a group on one channel.

You can turn MIDI clock and start and stop on or off, set which note the metronome plays, and choose the CC numbers that control mode sends.

## 14. Colour that means something

Lights. Each group has its own colour, so you always know which group the pads are showing, and you can change them here.

Pads only light up when they mean something: the selected sound, sounds that have notes in the pattern, and whatever you’re playing. They don’t all glow at once.

There’s also a colour test, which I used to work out how the Mikro’s colours are encoded. More on that in a second.

## 15. Reverse engineered, carefully

A quick word on how this works, because it’s the part I find most interesting.

I recorded the USB traffic between the Mikro and Native Instruments’ software, one action at a time: press pad one softly, press it hard, turn the encoder, light one LED. From those captures I worked out the format of every message: how the pads report pressure, how the buttons and the touch strip are packed, how the lights are set and how pictures get drawn on the screen.

The pad colours were a fun one. It turned out each light takes a colour number times four plus a brightness, so I built that colour test page to confirm it.

It’s all written up in a protocol document in the repo, with the captures as evidence, so anyone else can build on it.

And it’s safe. The app only ever sends two kinds of message to the device: lights and screen. It never writes to firmware, and it doesn’t touch NI’s licensing at all.

## 16. Free, open, and it updates itself

The app is free and open source. When I release a new version it shows a banner, and one click updates it and restarts. Updates are signed, so the app only installs builds that really came from me.

There’s no telemetry. The update check is the only time it goes online.

Your settings live in a plain text file, so you can back them up, share them or edit them by hand. The app picks up changes the moment you save. Your patterns and scenes are saved too, so everything is still there next time.

## 17. github.com/gcoulby/ maschine-mikro-mk3-native-host

That’s the Mikro MK3 Host. The link’s in the description. Grab the installer from the Releases page and you can be playing in VCV in a couple of minutes.

It’s a hobby project and the Mikro is the only controller it supports, but if you hit a bug or there’s a Maschine feature you miss, open an issue on GitHub. And if you make something with it, I’d love to hear it.

Thanks for watching.

[End card: 10 seconds of the beat built earlier.]
