# Quick start

Mikro MK3 Host talks to the Maschine Mikro MK3 directly, in the same native mode Native Instruments’ software uses, and sends everything out as MIDI. Setup takes a couple of minutes.

## 1. Install

Download `Mikro MK3_x.y.z_x64-setup.exe` from the [latest release](https://github.com/gcoulby/maschine-mikro-mk3-native-host/releases/latest) and run it. From then on the app checks for updates when it starts and installs them with one click.

## 2. Close Maschine

Close **Maschine 2** and **Controller Editor**: they overwrite the lights and the screen. NIHardwareService can stay installed. If one is running, the app shows a yellow banner naming it.

## 3. Make a MIDI port

Windows has no built-in virtual MIDI cable. Install [loopMIDI](https://www.tobias-erichsen.de/software/loopmidi.html) and add a port. Then:

- in the app, open **MIDI** and pick that port;
- in your DAW or VCV Rack, pick the same port as a MIDI input.

## 4. Test

On the **Overview** page each step goes green when it’s done. Press **Test note** and watch your DAW’s MIDI light, then play the pads.

![Overview page: setup checklist, live view and activity log](../../docs/screenshots/overview.png)

::: tip Firmware
The app only sends the two messages that set the lights and draw the screen. It never writes to firmware, flash or the bootloader. Unplug the Mikro and it behaves exactly as before.
:::
