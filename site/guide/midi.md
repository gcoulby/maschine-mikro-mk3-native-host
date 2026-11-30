# MIDI routing

Choose the output port and how channels are used on the **MIDI** page.

| Routing | Pad and Step notes | Keyboard and Chords notes | Good for |
|---|---|---|---|
| **Split** (default) | Group channel: A = 1 … H = 8 | Group keys channel: A = 9 … H = 16 | A drum kit and a synth per group |
| **Per sound** | Pad N on channel N | The selected pad’s channel | VCV Rack, one module per pad |
| **Per group** | Everything from a group on its channel | | One instrument per group |

Group channels can also be changed per group on the Perform page.

## Sync and metronome

MIDI clock (24 ppqn) and start/stop/continue go out while the sequencer runs; both can be turned off. The metronome plays note 60 on channel 16 by default.

![MIDI page](../../docs/screenshots/midi.png)
