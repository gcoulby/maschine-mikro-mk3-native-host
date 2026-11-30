# Maschine Mikro MK3 — native-mode protocol

Source of truth. Every claim cites evidence. `CONFIRMED` = directly observed
in a capture/descriptor dump. `HYPOTHESIS` = inferred, needs a test.

Evidence files referenced below live in `captures/descriptors/` and
`captures/hidlogs/` (timestamps in filenames),
`captures/usb-mikro/` and `captures/replay/`.

USB captures: `captures/usb-mikro/*.mikro.pcap` are Mikro-only copies of
the full-bus USBPcap files (which stay local and gitignored because they
contain other devices' traffic). Made by `tools/filter_pcap.py`. Packet
bytes and timestamps are unchanged, so all times quoted here hold.
`derived/` is gitignored. Rebuild it with `bash tools/regen_derived.sh`.

---

## 1. Device identity

| Field | Value | Status | Evidence |
|---|---|---|---|
| VID | `0x17CC` (Native Instruments) | CONFIRMED | `usb_device_20261130_090530.bin` off 0x08 |
| PID | `0x1700` | CONFIRMED | same, off 0x0A |
| bcdDevice | `0x0052` | CONFIRMED | same, off 0x0C |
| bcdUSB | `0x0200` (USB 2.0 full/high speed, EP0 max 64) | CONFIRMED | same, off 0x02, 0x07 |
| Device class | `EF/02/01` (misc / IAD) | CONFIRMED | same, off 0x04 |
| Strings | 1 "Native Instruments", 2 "Maschine Mikro MK3", 3 serial, 4 "Maschine Mikro MK3 HID", 5 "Maschine Mikro MK3 DFU" | CONFIRMED | `usb_descriptors_20261130_090530.txt` |

Device descriptor (18 B):
```
0000: 12 01 00 02 ef 02 01 40 cc 17 00 17 52 00 01 02
0010: 03 01
```

## 2. Configuration and interfaces

Config descriptor, 59 B (`usb_config0_20261130_090530.bin`):
```
0000: 09 02 3b 00 02 01 00 80 f0 09 04 00 00 02 03 00
0010: 00 04 09 21 11 01 00 01 22 ef 01 07 05 81 03 40
0020: 00 01 07 05 01 03 40 00 0a 09 04 01 00 00 fe 01
0030: 01 05 09 21 09 ff 00 40 00 10 01
```

| Off | Descriptor | Decoded | Status |
|---|---|---|---|
| 0x00 | Configuration | 2 interfaces, bus powered (`0x80`), 480 mA (`0xF0`×2) | CONFIRMED |
| 0x09 | Interface 0 | HID (`03/00/00`), 2 endpoints, iInterface=4 | CONFIRMED |
| 0x12 | HID | bcdHID 1.11, 1 report descriptor, **length 0x01EF = 495 B** | CONFIRMED |
| 0x1B | Endpoint | `0x81` IN, interrupt, 64 B, bInterval 1 | CONFIRMED |
| 0x22 | Endpoint | `0x01` OUT, interrupt, 64 B, bInterval 1 | CONFIRMED |
| 0x29 | Interface 1 | DFU runtime (`FE/01/01`), 0 endpoints, iInterface=5 | CONFIRMED |
| 0x32 | DFU functional | bmAttributes `0x09` (WillDetach, CanDnload), detach timeout 255 ms, wTransferSize 64, bcdDFU 1.10 | CONFIRMED |

Consequences:
- **No bulk endpoint, no USB-MIDI interface.** Everything (input, LEDs,
  display) goes over HID interrupt EP 0x81/0x01. CONFIRMED by descriptor.
- Output reports larger than 63 B (e.g. `0xE0`, 265 B) must be split over
  several 64 B interrupt packets by the HID stack. HYPOTHESIS on the exact
  framing; check in a USBPcap capture.
- **Interface 1 (DFU) is off limits.** Never send anything to it.

Windows drivers (from `Get-PnpDeviceProperty`, 2026-11-30):

| Node | Driver | Note |
|---|---|---|
| Composite | `usbccgp` (Microsoft) | |
| IF0 HID | `HidUsb`, `input.inf` (Microsoft, inbox) | NI software talks to it from user mode via HID APIs. hidapi works with no driver swap. CONFIRMED (hidapi open + feature reads succeeded with NIHardwareService running). |
| IF1 DFU | `nimm3dfu`, `oem81.inf`, NI v6.0.0.24 | Do not touch. |

## 3. HID report map

Source: `HidP_GetCaps`/`GetButtonCaps`/`GetValueCaps` via
`tools/enumerate_hid.py` → `hid_enum_20261130_090420.json`. All usages are on
vendor page `0xFF01`. Top-level collection usage `0x00`.

**Raw report descriptor: CONFIRMED, 495 B.** Captured from Windows'
`GET_DESCRIPTOR(0x22)` on physical replug,
`captures/usb-mikro/replug_20261130_094351.mikro.pcap` t=15.328 s, device address 19.
Extracted to `derived/hid_report_descriptor_raw.bin`, with a pretty-printed
version in `derived/hid_report_descriptor_raw.txt` (by `tools/pcap_events.py
--hid-desc`). It agrees with the HidP caps below on every report ID, size and
count. hidapi's reconstruction (`captures/descriptors/hid_report_descriptor_reconstructed_20261130_090420.bin`,
411 B) is not byte-identical. Don't use it.

Structure: one application collection (page 0xFF01, usage 0x00) holding one
logical collection per report ID. All items Var, Abs, no Units.

Data vs Constant (main item flags, from the raw descriptor). This tells us
what the host is expected to write:

| Report | Fields flagged Constant (read-only info) | Fields flagged Data |
|---|---|---|
| FEAT `D0` | none | all (u16, u16, 0..10, 0..100, 26 B), a settable block |
| FEAT `D8` | all | none |
| FEAT `D9` | all | none |
| FEAT `F8` | E1 (128), E2 (32), E3 (1), E4, E5 | E7 (0..100), E6 (0..100), E8 (bool): settable display params? HYPOTHESIS: brightness / contrast / invert |

Byte lengths below include the report ID byte. Windows max lengths:
input 64, output 265, feature 33.

### Input (device → host, EP 0x81)

| ID | Contents per caps | Length | Status |
|---|---|---|---|
| `0x01` | 48 × 1-bit (usage 0x02), 2 × 4-bit 0..15 (usage 0x03), 3 × u16 (usage 0x44) | 1+6+1+6 = 14 | CONFIRMED (caps) |
| `0x02` | 63 × u8 (usage 0x28) | 64 | CONFIRMED (caps) |

Observed (`captures/hidlogs/idle_ni_service_running_20261130_090555.log`):
no input reports in 3 s of idle. Input is change-driven. CONFIRMED for idle.

Input is delivered to a second HID reader (hidapi) while NIHardwareService
has the device open, with no host command needed. CONFIRMED,
`captures/hidlogs/session_20261130_094655.log`.

#### 3.0 Input evidence session

`captures/hidlogs/session_20261130_094655.log`, recorded by
`tools/record_input.py`. t is seconds from recorder start (≈09:46:55). The
user's account of the actions: pad 1 ×5, Play ×5, strip swipe ×5, encoder
5 gestures right then 5 left, starting 09:49:00 (t≈125). Two earlier stray
bursts (t=60.7, 120.2) are excluded. Decoded with
`tools/decode_input.py --from 125` → `derived/session_094655_decoded.txt`.

Bit notation: `bN.k` = byte offset N in the report (byte 0 = report ID), bit k
(0 = LSB).

#### 3.1a Input `0x01`: buttons, encoder, strip (14 B)

```
off: 00 | 01 02 03 04 05 06 | 07          | 08 09   | 10 11   | 12 13
     01 | button bits (48)  | enc nibbles | u16 ts? | u16 strip | u16 ?
```

| Field | Location | Evidence (session_20261130_094655) | Status |
|---|---|---|---|
| Report length | 14 B incl. ID | GET_REPORT wLength 14 (replug pcap) | CONFIRMED |
| PLAY button | `b3.6` | 5 down/up pairs at t=168.825–171.255, matching "Play ×5" | CONFIRMED |
| Encoder touch | `b6.0` | 10 down/up pairs between t=175.381 and 181.932, i.e. one per encoder gesture (5 R + 5 L). Set the whole time the hand is on the knob. | CONFIRMED (touch, not press: no press was done) |
| Encoder position | `b7` low nibble, 0..15 wrapping | 55 steps of +1 (t=176.465–178.73) then 60 of −1 (t=179.637–181.88). Never a skip. | CONFIRMED. Clockwise = +1 (user turned right first). |
| `b7` high nibble | | always 0 | unknown (2nd encoder slot? unused) |
| Touch strip position | u16 LE at off 10 | about 5 swipes, each rising 1 → 200 over ~0.4 s, then 0 (e.g. t=172.234 → 172.609 `c6 00` → 172.655 `00 00`) | CONFIRMED range 0..200, 0 = not touched. Which end is 1 vs 200: HYPOTHESIS (rising with a left-to-right swipe). |
| u16 at off 8 | | increases by exactly 25 per 25 ms during strip activity (e.g. `0x39a3`→`0x3a39`…), unchanged otherwise | HYPOTHESIS: device ms timestamp latched on strip updates, wraps at 65536 |
| u16 at off 12 | | always 0 | unknown (2nd touch point / pressure?) |
| Other button bits | see table below | | |

**Button bit map.** Source: `session_20261130_094655.log` t=388.3–417.3.
Each button was pressed once, in groups, in the order the user listed. Every
press toggled exactly one bit, down then up. Groups B, C, D and the encoder
push had exactly as many presses as names, so the mapping inside them is
CONFIRMED by press order. In group A, 13 names produced only 12 presses, so
one press didn't register (see the note under the table).

| Bit | Name | t down (s) | Group | Status |
|---|---|---|---|---|
| `b4.3` | PAD MODE | 388.341 | A | CONFIRMED |
| `b4.4` | KEYBOARD | 388.791 | A | CONFIRMED |
| `b4.5` | CHORDS | 389.291 | A | CONFIRMED |
| `b4.6` | STEP | 389.741 | A | CONFIRMED |
| `b5.6` | MUTE | 390.800 | A | CONFIRMED |
| `b5.5` | SOLO | 391.260 | A | CONFIRMED |
| `b5.4` | SELECT | 391.718 | A | CONFIRMED |
| `b5.3` | DUPLICATE | 392.156 | A | CONFIRMED |
| `b5.2` | VARIATION | 392.627 | A | CONFIRMED |
| `b5.1` | EVENTS | 393.096 | A | CONFIRMED |
| `b5.0` | PATTERN | missed here; 886.677 in the count test | A | CONFIRMED (see note). **Flaky contact on this unit.** |
| `b4.7` | SCENE | 394.005; 888.336 in the count test | A | CONFIRMED |
| `b4.2` | FIXED VEL | 394.463; 881.782 / 882.592 / 883.512 in the count test | A | CONFIRMED |
| `b3.6` | PLAY | 395.721 | B | CONFIRMED (also 3.0 session) |
| `b3.7` | REC | 396.171 | B | CONFIRMED |
| `b4.0` | STOP | 396.601 | B | CONFIRMED |
| `b4.1` | SHIFT | 397.071 | B | CONFIRMED |
| `b3.2` | RESTART | 397.539 | B | CONFIRMED |
| `b3.3` | ERASE | 397.979 | B | CONFIRMED |
| `b3.4` | TAP | 398.430 | B | CONFIRMED |
| `b3.5` | FOLLOW | 398.861 | B | CONFIRMED |
| `b2.6` | GROUP | 399.300 | B | CONFIRMED |
| `b2.7` | AUTO | 399.760 | B | CONFIRMED |
| `b3.0` | LOCK | 400.190 | B | CONFIRMED |
| `b3.1` | NOTE REPEAT | 400.620 | B | CONFIRMED |
| `b2.2` | PITCH | 401.108 | C | CONFIRMED |
| `b2.3` | MOD | 401.528 | C | CONFIRMED |
| `b2.4` | PERFORM | 401.978 | C | CONFIRMED |
| `b2.5` | NOTES | 402.418 | C | CONFIRMED |
| `b1.0` | MASCHINE | 403.434 | D | CONFIRMED |
| `b1.1` | FAVORITES | 403.887 | D | CONFIRMED |
| `b1.2` | SEARCH | 404.317 | D | CONFIRMED |
| `b1.3` | VOLUME | 405.875 | D | CONFIRMED |
| `b1.4` | SWING | 406.297 | D | CONFIRMED |
| `b1.5` | TEMPO | 406.748 | D | CONFIRMED |
| `b1.6` | PLUGIN | 407.725 | D | CONFIRMED |
| `b1.7` | SAMPLE | 408.178 | D | CONFIRMED |
| `b2.0` | LEFT (arrow) | 408.628 | D | CONFIRMED |
| `b2.1` | RIGHT (arrow) | 409.118 | D | CONFIRMED |
| `b5.7` | ENCODER PUSH | 417.095 | after encoder turns | CONFIRMED |
| `b6.0` | ENCODER TOUCH | | | CONFIRMED (3.0 session) |
| `b6.1`–`b6.7` | unused | never seen | | |

Group A resolution, an order-independent count test. Same log,
t=881–889: the user pressed FIXED VEL ×3, PATTERN ×2, SCENE ×1.

| Bit | Toggles | Hold times |
|---|---|---|
| `b4.2` | 3 | 300, 310, 230 ms → FIXED VEL |
| `b5.0` | 1 | **30 ms** → PATTERN (2nd press not registered) |
| `b4.7` | 1 | 320 ms → SCENE |

This agrees with the first pass: there, the 0.91 s gap between EVENTS
(393.10) and `b4.7` (394.00), against ~0.46 s for every other neighbouring
press, is the missed PATTERN press. `b4.7` = SCENE and the last press `b4.2` =
FIXED VEL, both in list order. The reading PATTERN = `b4.7` with SCENE missed
contradicts the position of that gap.

Hardware note: PATTERN on this unit registers only briefly (30 ms) or not at
all on normal presses. It's a device issue, not a protocol one. The app
shouldn't impose a minimum hold time.

Also from this session: the strip swipes happened at t=411.8–413.2 (after
RIGHT), not between NOTE REPEAT and PITCH as listed. The encoder gave 7 × +1
then 7 × −1 (t=415.66–416.34), then the push.

Example (strip mid-swipe, t=172.459):
`01 00 00 00 00 00 00 00 84 3a 27 00 00 00` → ts 0x3a84, strip 39.

Example (Play down, t=168.825):
`01 00 00 40 00 00 00 00 74 6e 00 00 00 00`.

#### 3.1b Input `0x02`: pads (64 B)

```
off: 00 | 01   02            03      | 04 05 06 | ... up to 21 entries | 00 00 00 = end
     02 | idx  flags<<4|v_hi  v_lo   | next entry
```

| Field | Evidence | Status |
|---|---|---|
| Entries of 3 bytes, terminated by `00 00 00` | consistent across all 1240 `0x02` reports in session; 63 = 21 × 3 | HYPOTHESIS (fits all data) |
| Pad 1 (bottom-left) = index **12** (`0x0C`) | exactly 5 hit sequences on idx 12 at t=165.664, 166.166, 166.658, 167.160, 167.671 | CONFIRMED |
| Value = 12-bit `(b1 & 0x0F) << 8 \| b2` | peaks 4095 (`4f ff`) on every pad-1 hit | CONFIRMED range 0..4095 |
| Flags (high nibble of byte 2 of entry) | a hit from idle = first entry flag `1`, then flag `4` while held, then flag `3` with value 0 at release. A tap on a pad already reading non-zero starts with flag `0` instead (idx 13 at t=380.973: `0d 01 b2`). Flag `2` seen once (idx 9). | HYPOTHESIS, weak. Don't rely on flags for note-on yet. Use value thresholds. |
| Neighbour / resting values | idx 9 and 13 (pads 6 and 2) read about 5–40 with flag 4 even when untouched (e.g. t=395.0–396.2 while pressing PLAY/REC). Others do so only when the hand is near. | CONFIRMED observed. Needs a per-pad noise floor/threshold in the app. |

Example (pad 1 onset then pressure, t≈165.66):
`02 0c 1c 67 …` → idx 12, flag 1, value 0xC67 = 3175.
`02 0c 4f ff …` → idx 12, flag 4, value 4095.

**Pad index map: CONFIRMED for all 16.** Pads 1–16 were tapped in order
(1 = bottom-left, row by row upward) at t=380.48–387.78 in
`session_20261130_094655.log`. Indices seen, in tap order:
12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3. So idx is row-major from
the **top-left**:

```
          col0 col1 col2 col3
top row     0    1    2    3      pads 13 14 15 16
            4    5    6    7      pads  9 10 11 12
            8    9   10   11      pads  5  6  7  8
bottom     12   13   14   15      pads  1  2  3  4
```

`pad = (3 - idx // 4) * 4 + idx % 4 + 1` (`tools/decode_input.py: pad_number`).

### Output (host → device, EP 0x01)

| ID | Contents per caps | Length | HYPOTHESIS |
|---|---|---|---|
| `0x80` | 80 × u8, logical 0..127 | 81 | LED brightness/colour indices (buttons + 16 pads + strip) |
| `0xE0` | 4 × u16 (usages 0xEB–0xEE), 256 × u8 (0xEF) | 265 | display blit, see 3.1 |
| `0xF3` | 1 × u8, 0..10 | 2 | unknown. **Do not send.** |
| `0xF4` | 1 × u8 + 31 × u8 | 33 | unknown, command-like. **Do not send.** |

### 3.1 Output `0xE0`: display blit

Observed: NIHardwareService sends exactly two `0xE0` reports right after
reconnecting, 36 ms apart
(`captures/usb-mikro/plugin_handshake_USBPcap3_20261130_093722.mikro.pcap`, t=10.059 s
and t=10.096 s, device address 16). It goes out as a single 265-byte
interrupt OUT URB on EP 0x01. CONFIRMED.

```
off: 00 | 01 02 | 03 04 | 05 06 | 07 08 | 09 .. 264
#1 : e0 | 00 00 | 00 00 | 80 00 | 02 00 | ff × 256
#2 : e0 | 00 00 | 02 00 | 80 00 | 02 00 | ff × 256
```

| Off | Type | #1 | #2 | Reading | Status |
|---|---|---|---|---|---|
| 0 | u8 | `E0` | `E0` | report ID | CONFIRMED |
| 1 | u16 LE | 0 | 0 | x start (pixels) | HYPOTHESIS |
| 3 | u16 LE | 0 | 2 | y start in 8-row pages | HYPOTHESIS |
| 5 | u16 LE | 128 | 128 | width in pixels | HYPOTHESIS |
| 7 | u16 LE | 2 | 2 | height in 8-row pages | HYPOTHESIS |
| 9 | 256 × u8 | all `FF` | all `FF` | pixels, probably page format: 1 byte = 8 vertical pixels | HYPOTHESIS |

Supporting arithmetic: 128 × 2 pages × 8 rows / 8 = 256 B = payload size, and
two writes at page 0 and page 2 cover 4 pages = 32 rows = the full height
reported by feature `0xF8`.

**Confirmed by rendering** (`captures/usb-mikro/maschine_open_20261130_100359.mikro.pcap`,
39 `0xE0` writes, rebuilt with `tools/render_display.py --mode page` →
`derived/display/maschine_open_20261130_100359_page_*.png`):

| Item | Finding | Status |
|---|---|---|
| Header | `x` (px), `y` (8-row page), `w` (px), `h` (pages), u16 LE each | CONFIRMED. Partial writes (e.g. `x=4 y=0 w=71 h=2` at t=41.278 when pad 2 was selected, which changed "1 Sound 1" to "2 Sound 2") land exactly in that rectangle. |
| Pixel packing | `for page in 0..h: for col in 0..w: 1 byte`. Bit 0 = top row of the page, bit 7 = bottom (SSD1306-style page format) | CONFIRMED. Page mode gives legible text ("1 Sound 1 / Empty", "5 Sound 5 / Humanize ± 15 %"). Row-major gives noise (`derived/display/..._row_004_*.png`). |
| Payload use | only the first `w × h` bytes are image data. The report is always 265 B, and bytes after `w × h` are filler. | CONFIRMED that the renderer needs only `w × h`. Filler content not characterised. |
| Polarity | majority of bytes are `FF` (background). NI clears with all `FF`. | CONFIRMED by replay: bit 0 = lit, bit 1 = dark. The echo demo drew all text that way, and the user read it normally with no inversion reported. |
| Update policy (NI) | full frame on load (t=17.28–17.43, four writes). After that only dirty rectangles, e.g. the value field x=89–115 on each encoder step, x=3 w=7 for an icon. Max seen ≈ 1 write per 40 ms. | CONFIRMED observed |

### 3.2 Output `0x80`: LEDs (81 B)

Source: `captures/usb-mikro/maschine_open_20261130_100359.mikro.pcap`, 17 `0x80`
writes from NIHardwareService / Maschine 2, interleaved with input in the same
capture (device address 19). NI sends the **whole 80-byte state every time**,
only when something changes. No periodic refresh.

```
off: 00 | 01 .. 39            | 40 .. 55            | 56 .. 80
     80 | button LEDs (39)    | pad LEDs (16)       | 25 LEDs, probably touch strip
```

| Range | Mapping | Evidence | Status |
|---|---|---|---|
| 1–39 | LED offset = button bit index + 1, where bit index = `(byte-1)*8 + bit` from input `0x01` (`b1.0` → 1 … `b5.6` → 39). Encoder push/touch have no LED. | DUPLICATE (`b5.3`, idx 35) → off 36 goes to 127 on press (t=42.420); VARIATION (`b5.2`, idx 34) → off 35 to 127 (t=42.820); SELECT (`b5.4`, idx 36) → off 37 to 127 while held (t=43.614), back on release. 39 LEDs = 39 non-encoder buttons. | CONFIRMED: 3 hits in the NI capture, plus `tools/echo_demo.py` lit offset bit+1 on every button press and the user reported no mismatch (2026-11-30). |
| 40–55 | LED offset = 40 + pad index (input `0x02` idx, row-major from the top-left) | pad 1 (idx 12) → 52, pad 2 (idx 13) → 53, pad 5 (idx 8) → 48. Selected pad = 10, pressed = 11, others = 1 (t=40.63–41.77). | CONFIRMED: NI capture plus echo demo, user reported correct pad lit. |
| 56–80 | 25 LEDs, probably the touch strip | 56 went 1 → 10 on ENCODER PUSH (t=50.333). Replay S5 chased 56→80 and the echo demo followed the finger along the strip; user reported working. | CONFIRMED: touch strip, 25 LEDs |

**Values (pads): `value = colour * 4 + brightness`.** CONFIRMED for pads on
2026-11-30 with the app's LED colour test (Lights page; `Engine::set_led_test`).
Pad N was set to `base + (N-1)*4 + b`, and the user reported the colours with a
photo.
- At b = 3 with base 0, the colour order matched the table below.
- Base 64: value 67 was dark orange, and every value from 71 to 127 showed the
  same yellow. This explains why 125–127 (the app's earlier defaults) are
  yellow.
- Changing b from 3 down to 0 made the pads **dimmer**, not off.
- Value 0 is off (colour 0, b 0).

| Index | Values | Colour (as seen) |
|---|---|---|
| 0 | 0–3 | white (0 = off) |
| 1 | 4–7 | red |
| 2 | 8–11 | red-orange |
| 3 | 12–15 | light orange |
| 4 | 16–19 | warm yellow / peach |
| 5 | 20–23 | yellow |
| 6 | 24–27 | lime (pale) |
| 7 | 28–31 | green |
| 8 | 32–35 | mint |
| 9 | 36–39 | cyan |
| 10 | 40–43 | turquoise / light blue |
| 11 | 44–47 | blue |
| 12 | 48–51 | plum (blue-violet) |
| 13 | 52–55 | violet |
| 14 | 56–59 | purple / pink |
| 15 | 60–63 | magenta |
| 16 | 64–67 | dark orange |
| — | 68–127 | yellow (index above range) |

This fits NI's capture: pad values 1 / 10 / 11 are colour 0 at b 1 and colour 2
(orange) at b 2 / 3. The brightness levels in between, and the exact hues, are
from a phone photo, so treat the names as approximate.

Buttons (offsets 1–39) and the strip (offsets 56–80) are not tested yet. NI
sent 124 / 125 / 127 to buttons, which looks like brightness on a single-colour
LED. HYPOTHESIS.

Startup sequence (t=17.22): one all-zero `0x80`, then all buttons = 125 and
pads/strip = 1, then display frames, then small adjustments (off 7 → 127,
21 and 28 → 124, 52 → 10 = pad 1 selected).

### 3.3 Output timing: the device paces writes

| Report | NI, submit→complete (`captures/usb-mikro/maschine_open_20261130_100359.mikro.pcap`) | Ours, hidapi `write()` blocking time (benchmark 2026-11-30) |
|---|---|---|
| `0x80` (81 B on the wire for NI) | median 12.2 ms (8.4–16.0), n=17 | median 16.0 ms (padded to 265 by Windows) |
| `0xE0` (265 B) | median 37.4 ms (32.5–40.1), n=39 | median 40.0 ms, **same for a 40-px-wide region** |

CONFIRMED: the device accepts output slowly, and the cost of a display write
doesn't depend on its size. Max ≈ 60–80 LED updates/s or ≈ 25 display
writes/s, and they share one OUT endpoint.

Under real use (`captures/replay/echo_20261130_103226.log`, 15 min,
v2 writer thread): LED writes n=112, median 16.0 ms, max 16.3 ms. Display
writes n=88, median 40.0 ms, max 40.3 ms. Stable, no outliers.

App consequences (CONFIRMED by the echo demo lag report: pads lagged a
bit and the strip a lot when the display was redrawn per input report):
- Output writes must run on their own thread and send the **latest** state
  only (coalesce), never a queue of stale frames.
- Send LEDs before the display. Redraw only dirty regions, one write at a time.
- MIDI/key output must come straight from the input thread and never wait
  on device output.

### Feature (control EP0, GET/SET_REPORT)

Read with GET_FEATURE only. Values from
`captures/hidlogs/idle_ni_service_running_20261130_090555.log`.

| ID | Caps layout | Read value | HYPOTHESIS |
|---|---|---|---|
| `0xD0` | u16, u16, u8 (0..10), u8 (0..100), 26 × u8 | `0001` `1700` `0a` `64` `ff×26` | 2nd u16 = PID `0x1700` (LE). 0x0a/0x64 at max: settings (e.g. brightness 100%?). |
| `0xD8` | 2×u16, 2×u16, 4×u16, u8, 15×u8 | `0100` `1700` `db85 0000` `1e3b 885d` `0000 0000` `01` `ff…` | PID; **u32 `0x000085DB` = serial** (matches string 3); u32 `0x5D883B1E` = 1569209118 = 2019-09-23 UTC as unix time (build/manufacture date?). |
| `0xD9` | 32 × u8 | 25 ASCII chars + NULs | device-unique ID string. **Redacted.** May relate to product registration, which is out of scope. Not needed for interop. |
| `0xF8` | u16, u16, u8, u8, u8, u8 (0..100), u8 (0..100), bool | `0080` `0020` `01` `00` `00` `00` `64` `00` (+1 pad byte) | **display info: 128 × 32, 1 bpp.** Same link collection usage (0xE0) as output `0xE0`. The 0..100 fields may be brightness/contrast. |

Note: `0xF8` returned 12 bytes although caps sum to 11 (+ID). Trailing `00`
is extra. Unexplained.

## 4. Init / handshake

### 4.1 NIHardwareService reconnect (driver restart, not a physical replug)

From `captures/usb-mikro/plugin_handshake_USBPcap3_20261130_093722.mikro.pcap`,
Mikro at address 16. Triggered by `pnputil /restart-device` on MI_00, which
reported "reboot needed", so the restart was partial: Windows did not
re-read the HID report descriptor. The `t=0` descriptor packets in the file
are USBPcap's injected copies, not real traffic.

| t (s) | Dir | Request | Data back |
|---|---|---|---|
| 9.885–9.913 | ctrl IN | GET_DESCRIPTOR string 4, 1, 4, 3, 4 (lang 0409) | "…MK3 HID", "Native Instruments", serial |
| 9.914 | ctrl IN | GET_REPORT FEATURE `0xF8`, wLength 11 | `f8 80 00 20 00 01 00 00 00 64 00` |
| 9.926 | ctrl IN | GET_REPORT FEATURE `0xD0`, wLength 33 | `d0 01 00 00 17 0a 64 ff…` |
| 9.932 | ctrl IN | GET_REPORT INPUT `0x01`, wLength 14 | `01 00 00 00 00 00 00 00 00 00 00 00 00 00` |
| 9.938 | ctrl IN | GET_REPORT FEATURE `0xD0` | same as above |
| 10.059 | int OUT | `0xE0` page 0–1, all `FF` | |
| 10.096 | int OUT | `0xE0` page 2–3, all `FF` | |
| 10.22–12.21 | ctrl IN | more string-4 reads | |

Notes:
- **No SET_REPORT, no feature write, no LED report, no vendor request.**
  Apart from clearing the display, the service only reads. HYPOTHESIS:
  native mode needs no handshake, and the host can simply open the HID and
  read. To confirm in replay (step 5).
- GET_REPORT INPUT `0x01` with wLength 14 confirms input report `0x01` is
  14 bytes including the ID. CONFIRMED. With nothing pressed it is all zeros.
- With wLength 11, feature `0xF8` returns 11 bytes, which matches the caps.
  The 12th byte from the earlier hidapi read was a hidapi/Windows artefact.

### 4.1b Physical replug (cold connect): CONFIRMED

`captures/usb-mikro/replug_20261130_094351.mikro.pcap`. Old address 16 disappears,
device re-enumerates as **address 19** at t=15.209 s. Full sequence:

| t (s) | Who (inferred) | Request | Result |
|---|---|---|---|
| 15.209–15.254 | Windows USB stack | GET_DESCRIPTOR device, config (9 then 59), SET_CONFIGURATION 1 | as in section 2 |
| 15.264–15.318 | Windows | string 4, string 5 (len probe then full) | |
| 15.321 | HidUsb | SET_IDLE (bm 0x21) | **STALL** (status `c0000004`). Normal: the device doesn't implement it. |
| 15.328 | HidUsb | GET_DESCRIPTOR HID report (bm 0x81, wLength 559) | 495 B report descriptor |
| 15.379 | Windows | GET_STATUS device | `00 00` |
| 15.390–15.456 | Windows / NIHardwareService | strings 5, 4, 1, 3 | |
| 15.456 | NIHardwareService | GET_FEATURE `F8` | `f8 80 00 20 00 01 00 00 00 64 00` |
| 15.462 | NIHardwareService | GET_FEATURE `D0` | `d0 01 00 00 17 0a 64 ff…` |
| 15.468 | NIHardwareService | GET_REPORT INPUT `01` | 14 B of zeros |
| 15.474 | NIHardwareService | GET_FEATURE `D0` | same |
| 15.592 | NIHardwareService | OUT `E0` y=0, h=2, all `FF` | |
| 15.628 | NIHardwareService | OUT `E0` y=2, h=2, all `FF` | |
| 15.85–17.86 | ? | repeated string-4 reads, about every 0.5–1.5 s | |

**From cold connect onward the host sends no SET_REPORT, no SET_FEATURE,
no vendor request and no LED report.** The device needs no unlock to send
input. HYPOTHESIS, strongly supported: a third-party host only has to open
the HID interface, can optionally read F8/D0, and can then read input and
write `0x80`/`0xE0`. Replay (step 5) will confirm.

### 4.1c Host replay: CONFIRMED

`tools/replay_out.py`, log `captures/replay/replay_*.log` (2026-11-30).
NIHardwareService running, Maschine 2 closed. The script opened the HID with
hidapi, sent **no init of any kind**, and wrote only `0x80` and `0xE0`
(160 reports). The user confirmed the device's LEDs and screen visibly
responded ("I seen the device light up - those actions worked").

- Output works with no handshake. CONFIRMED.
- A second process can drive outputs while NIHardwareService holds the
  device. CONFIRMED.
- Windows/hidapi pads every write to the max output length (265). The 81-byte
  `0x80` reports went out as `WriteFile` of 265 (ret=265), and the LEDs still
  worked. Whether the wire carried 81 or 265 bytes isn't captured. Either
  way, the device accepts it. CONFIRMED (works).
- Per-step visual results (polarity, colour encoding, LED offset map) weren't
  reported individually. Being verified with `tools/echo_demo.py`.

### 4.2 Idle

`captures/usb-mikro/idle_ni_service_USBPcap3_20261130_093752.mikro.pcap`: 30 s with
NIHardwareService running and Maschine closed. **Zero** Mikro traffic in
either direction (only injected descriptors). No keepalive. CONFIRMED for
this configuration.

### 4.3 Still needed

- Traffic while Maschine 2 / Controller Editor is open (LEDs, display).

## 5. Open questions

1. What does the host send at connect (if anything) to put the device in
   native mode / light it up? (USBPcap, plug-in capture.)
2. Byte layout of input `0x01` and `0x02`. (hidapi captures, no admin.)
3. LED index map for `0x80`, and colour vs brightness encoding.
4. `0xE0` header semantics and pixel packing (row-major vs column/page).
5. What are `0xF3` / `0xF4`? (Static analysis of NIHardwareService before any send.)
6. How does "MIDI mode" work, given there is no USB-MIDI interface? See `modes.md`.
