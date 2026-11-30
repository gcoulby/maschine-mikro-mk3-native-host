#!/usr/bin/env bash
# Regenerate derived/ (gitignored) from committed evidence. Run from repo root:
#   bash tools/regen_derived.sh
set -euo pipefail
PY=.venv/Scripts/python.exe; [ -x "$PY" ] || PY=python
mkdir -p derived

# Raw HID report descriptor + replug event list (protocol.md 3, 4.1b)
$PY tools/pcap_events.py captures/usb-mikro/replug_20261130_094351.mikro.pcap \
    --hid-desc derived/hid_report_descriptor_raw.bin > derived/replug_events.txt
sed -n '/^# HID report descriptor/,$p' derived/replug_events.txt | tail -n +2 \
    > derived/hid_report_descriptor_raw.txt

# Input decode of the evidence session (protocol.md 3.0, 3.1a, 3.1b)
S=captures/hidlogs/session_20261130_094655.log
$PY tools/decode_input.py "$S" --from 125 --to 190 > derived/session_094655_decoded.txt
$PY tools/decode_input.py "$S" --from 190 > derived/session_094655_decoded_part2.txt
$PY tools/record_input.py --analyse "$S" > derived/session_20261130_094655_bursts.txt

# Display reconstruction (protocol.md 3.1)
$PY tools/render_display.py captures/usb-mikro/maschine_open_20261130_100359.mikro.pcap --mode page > /dev/null
$PY tools/render_display.py captures/usb-mikro/maschine_open_20261130_100359.mikro.pcap --mode row --every 4 > /dev/null
echo "derived/ regenerated"
