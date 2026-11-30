# Troubleshooting

| What you see | What to do |
|---|---|
| Lights or screen get overwritten | Maschine 2 or Controller Editor is running. Close it; the yellow banner names it. |
| “Found but couldn’t be opened” | Another program holds the Mikro. Close it, then unplug and replug. |
| No MIDI in the DAW | Pick the same loopMIDI port in the app and the DAW, then press **Test note** on the Overview page. |
| Key shortcuts do nothing | They pause while the app window is in front. Click into your DAW. |
| Screen says MIDI MODE | Press <kbd>SHIFT</kbd>+<kbd>MASCHINE</kbd> to return. |
| Hits feel too soft or too hard | Adjust the curve and thresholds on the Pad feel page while watching the live reading. |
| macOS: “can’t be opened” or “damaged” | The app isn’t notarized. Right-click it and choose Open, or run `xattr -cr "/Applications/Mikro MK3.app"`. |
| macOS: the Mikro isn’t found | Allow the app under System Settings › Privacy & Security › Input Monitoring, then restart it. |
| Something else | [Open an issue](https://github.com/gcoulby/maschine-mikro-mk3-native-host/issues) with what you pressed and what the activity log shows. |
