# Quick start

Mikro MK3 Host talks to the Maschine Mikro MK3 directly, in the same native mode Native Instruments’ software uses, and sends everything out as MIDI. Setup takes a couple of minutes.

## 1. Install

Download from the [latest release](https://github.com/gcoulby/maschine-mikro-mk3-native-host/releases/latest):

- **Windows:** `Mikro MK3_x.y.z_x64-setup.exe`. Run it.
- **macOS** (11 or newer, Apple silicon and Intel): the `.dmg`. Drag the app to Applications. It isn’t notarized, so the first time right-click it and choose **Open**.

From then on the app checks for updates when it starts and installs them with one click.

::: warning macOS is new
The macOS build is made automatically but hasn’t been tested on a Mac yet. Key shortcuts are Windows-only for now; MIDI, the lights and the screen should work. If macOS asks for **Input Monitoring** permission, allow it so the app can read the controller. Please [report what you find](https://github.com/gcoulby/maschine-mikro-mk3-native-host/issues).
:::

## 2. Close Maschine

Close **Maschine 2** and **Controller Editor**: they overwrite the lights and the screen. NIHardwareService can stay installed. If one is running, the app shows a yellow banner naming it.

## 3. Make a MIDI port

- **Windows** has no built-in virtual MIDI cable: install [loopMIDI](https://www.tobias-erichsen.de/software/loopmidi.html) and add a port.
- **macOS** has one: open *Audio MIDI Setup*, choose *Window › Show MIDI Studio*, double-click **IAC Driver** and tick *Device is online*.

Then:

- in the app, open **MIDI** and pick that port;
- in your DAW or VCV Rack, pick the same port as a MIDI input.

## 4. Test

On the **Overview** page each step goes green when it’s done. Press **Test note** and watch your DAW’s MIDI light, then play the pads.

![Overview page: setup checklist, live view and activity log](../../docs/screenshots/overview.png)

::: tip Firmware
The app only sends the two messages that set the lights and draw the screen. It never writes to firmware, flash or the bootloader. Unplug the Mikro and it behaves exactly as before.
:::
