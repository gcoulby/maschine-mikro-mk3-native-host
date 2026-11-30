<script setup lang="ts">
// The Mikro MK3 top panel. Click a control to read what it does; toggle SHIFT for the second layer.
// Functions mirror app/core/src/config.rs (MASCHINE_FUNCTIONS) and perform.rs (SHIFT + pads).
import { computed, ref } from "vue";

type Ctl = { id: string; label: string; x: number; y: number; w: number; h: number; kind: string; fn: string; sh: string; n?: number };

const F: Record<string, [string, string]> = {
  maschine: ["Sends its CC.", "MIDI mode: pads and buttons send plain notes and CCs."],
  favorites: ["Sends a CC. Bind it to anything on the Mapping page.", ""],
  search: ["Sends a CC. Bind it to anything on the Mapping page.", ""],
  plugin: ["Control mode: the encoder sends 8 CC parameters; ◀ ▶ page through them.", "Control mode with 8 macros."],
  sampling: ["Sends a CC. Bind it to anything on the Mapping page.", ""],
  volume: ["Hold and turn: main volume (CC 7), or the velocity of held steps.", ""],
  swing: ["Hold and turn: swing, or nudge held steps.", ""],
  tempo: ["Hold and turn: tempo, or tune held steps.", "Fine tempo steps."],
  left: ["Previous setting on the screen.", ""],
  right: ["Next setting on the screen.", ""],
  pitch: ["Touch strip sends pitch bend.", ""],
  mod: ["Touch strip sends the mod wheel.", ""],
  perform: ["Touch strip sends the perform CC.", ""],
  notes: ["Touch strip strums the notes on the pads.", ""],
  restart: ["Restart the pattern from the top.", ""],
  erase: ["Hold with a pad to erase that sound’s notes; with the encoder, automation.", ""],
  tap: ["Tap the tempo.", "Metronome on/off."],
  follow: ["Step pages follow the playhead.", ""],
  group: ["Hold and press pads 9–16 to pick group A–H. With MUTE/SOLO: mute or solo groups.", "Step mode."],
  auto: ["Hold and move the strip or encoder to record automation while playing.", ""],
  lock: ["Store a snapshot of the control values; press again to recall it.", "Forget the snapshot."],
  note_repeat: ["Hold with pads for note repeat, or arpeggio in Keyboard/Chords. Turn the encoder for the rate.", "Latch note repeat."],
  play: ["Start or stop the sequencer.", ""],
  rec: ["Record into the pattern (starts playback if stopped). Hold and turn: pattern length.", "One-bar count-in."],
  stop: ["Stop and go back to the start.", ""],
  shift: ["Hold for the second function of buttons and pads.", ""],
  fixed_vel: ["Fixed velocity on/off.", "16 velocities of the selected sound across the pads."],
  pad_mode: ["Pad mode: each pad plays one sound.", ""],
  keyboard: ["Keyboard mode: the selected sound across the pads, in the scale.", ""],
  chords: ["Chords mode: a chord on every pad.", ""],
  step: ["Step mode: the pads become 16 steps of the selected sound. Press again to stop editing a step.", ""],
  scene: ["Pads pick one of 16 scenes. An empty pad stores the current one.", ""],
  pattern: ["Pads pick one of 16 patterns. With ERASE: clear it. With DUPLICATE: copy there.", ""],
  events: ["Pads pick a sound; the encoder moves, tunes, re-velocities or lengthens all its notes.", ""],
  variation: ["Pads apply Humanize or Random (choose with ◀ ▶) to that sound’s notes.", ""],
  duplicate: ["Press a pad, then another, to copy a sound’s notes.", "Double the pattern."],
  select: ["Hold with a pad to select that sound without playing it.", ""],
  mute: ["Pads mute sounds. Tap to latch, hold for momentary.", ""],
  solo: ["Pads solo sounds. Tap to latch, hold for momentary.", ""],
};
const LB: Record<string, string> = {
  maschine: "MASCHINE", favorites: "★", search: "SEARCH", plugin: "PLUG-IN", sampling: "SAMPLING",
  volume: "VOLUME", swing: "SWING", tempo: "TEMPO", left: "◀", right: "▶",
  pitch: "PITCH", mod: "MOD", perform: "PERFORM", notes: "NOTES", restart: "RESTART", erase: "ERASE", tap: "TAP", follow: "FOLLOW",
  group: "GROUP", auto: "AUTO", lock: "LOCK", note_repeat: "NOTE REPEAT", play: "PLAY", rec: "REC", stop: "STOP", shift: "SHIFT",
  fixed_vel: "FIXED VEL", pad_mode: "PAD MODE", keyboard: "KEYBOARD", chords: "CHORDS", step: "STEP",
  scene: "SCENE", pattern: "PATTERN", events: "EVENTS", variation: "VARIATION", duplicate: "DUPLICATE", select: "SELECT", solo: "SOLO", mute: "MUTE",
};
const SP = ["Undo", "Redo", "Undo", "Redo", "Quantize", "Quantize 50%", "Nudge ◀", "Nudge ▶", "Clear", "Clear auto", "Copy", "Paste", "Semitone −", "Semitone +", "Octave −", "Octave +"];
const SC = ["#7fa6ff", "#7fa6ff", "#7fa6ff", "#7fa6ff", "#f2d43a", "#f2d43a", "#5fd6e0", "#5fd6e0", "#f39a3d", "#f39a3d", "#f39a3d", "#f39a3d", "#5fd37a", "#5fd37a", "#5fd37a", "#5fd37a"];

const btn = (id: string, x: number, y: number, w: number, h: number): Ctl => ({ id, label: LB[id], x, y, w, h, kind: "Button", fn: F[id][0], sh: F[id][1] });
const buttons: Ctl[] = [];
["maschine", "favorites", "search", "plugin", "sampling"].forEach((k, i) => buttons.push(btn(k, 30 + i * 112, 140, 100, 44)));
["volume", "swing", "tempo", "left", "right"].forEach((k, i) => buttons.push(btn(k, 30 + i * 112, 196, 100, 44)));
const row = (keys: string[], y: number) => keys.forEach((k, i) => buttons.push(btn(k, 30 + i * 140, y, 128, 44)));
row(["pitch", "mod", "perform", "notes"], 268);
row(["restart", "erase", "tap", "follow"], 392);
row(["group", "auto", "lock", "note_repeat"], 448);
row(["play", "rec", "stop", "shift"], 504);
buttons.push(btn("fixed_vel", 640, 30, 100, 52));
["pad_mode", "keyboard", "chords", "step"].forEach((k, i) => buttons.push(btn(k, 760 + i * 116, 30, 104, 52)));
["scene", "pattern", "events", "variation", "duplicate", "select", "solo", "mute"].forEach((k, i) => buttons.push(btn(k, 640, 96 + i * 58, 100, 46)));

const pads: Ctl[] = [];
for (let r = 0; r < 4; r++)
  for (let c = 0; c < 4; c++) {
    const n = (3 - r) * 4 + c + 1;
    const base = `Plays sound ${n} in Pad mode (a step, scale note or chord in the other modes).`;
    pads.push({
      id: `pad${n}`, n, label: String(n), x: 760 + c * 116, y: 96 + r * 116, w: 104, h: 104, kind: "Pad",
      fn: n >= 9 ? `${base} With GROUP held: group ${"ABCDEFGH"[n - 9]}.` : base, sh: `${SP[n - 1]}.`,
    });
  }
const extra: Record<string, Ctl> = {
  encoder: { id: "encoder", label: "Encoder", x: 0, y: 0, w: 0, h: 0, kind: "Encoder", fn: "Turn to change the setting on the screen; ◀ ▶ choose which. In Step mode with a step selected, it edits that step.", sh: "Fine steps." },
  strip: { id: "strip", label: "Touch strip", x: 0, y: 0, w: 0, h: 0, kind: "Touch strip", fn: "Pitch bend (springs back), mod wheel, perform CC or strum, chosen with the four buttons above it. Hold AUTO to record its moves.", sh: "" },
};

const shift = ref(false);
const cur = ref("play");
const sel = computed(() => extra[cur.value] ?? buttons.find((b) => b.id === cur.value) ?? pads.find((p) => p.id === cur.value)!);
const title = computed(() => (sel.value.kind === "Pad" ? `Pad ${sel.value.n}` : sel.value.label));
const padFill = (p: Ctl) => (shift.value ? SC[p.n! - 1] : p.n === 1 ? "#e5322d" : "#2c2c31");
const padInk = (p: Ctl) => (shift.value || p.n === 1 ? "#161616" : "#bdbbb5");
const lit = (b: Ctl) => b.id === "pad_mode" || (b.id === "shift" && shift.value);
const pick = (id: string) => (cur.value = id);
const key = (e: KeyboardEvent, id: string) => {
  if (e.key === "Enter" || e.key === " ") {
    e.preventDefault();
    pick(id);
  }
};
</script>

<template>
  <div class="cm">
    <div class="cm-device">
      <svg viewBox="0 0 1240 580" role="group" aria-label="Maschine Mikro MK3 top panel">
        <defs>
          <linearGradient id="cm-body" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#26262a" /><stop offset="1" stop-color="#18181b" /></linearGradient>
        </defs>
        <rect x="2" y="2" width="1236" height="576" rx="28" fill="url(#cm-body)" stroke="#34343a" stroke-width="2" />
        <rect x="30" y="30" width="330" height="86" rx="6" fill="#0b0d0c" stroke="#3a3a40" />
        <text x="46" y="64" fill="#e9f3ee" font-family="Consolas,monospace" font-size="22" font-weight="700">{{ shift ? "1UNDO 2REDO 5QUANT" : "PADS" }}</text>
        <text x="46" y="98" fill="#9fb3a9" font-family="Consolas,monospace" font-size="16">{{ shift ? "13/14 SEMI 15/16 OCT" : "A1  ♩ ▶ 120" }}</text>
        <g class="ctl" :class="{ on: cur === 'encoder' }" tabindex="0" role="button" aria-label="Encoder" @click="pick('encoder')" @keydown="key($event, 'encoder')">
          <circle class="b" cx="452" cy="73" r="40" fill="#2b2b30" stroke="#45454c" stroke-width="2" />
          <circle cx="452" cy="73" r="28" fill="#202024" />
          <rect x="450" y="47" width="4" height="14" rx="2" fill="#d9d7d2" />
        </g>
        <g class="ctl" :class="{ on: cur === 'strip' }" tabindex="0" role="button" aria-label="Touch strip" @click="pick('strip')" @keydown="key($event, 'strip')">
          <rect class="b" x="30" y="324" width="548" height="40" rx="20" fill="#202024" stroke="#3a3a40" />
          <text x="304" y="349" text-anchor="middle" fill="#8d8b86" font-size="15">TOUCH STRIP</text>
        </g>
        <g v-for="b in buttons" :key="b.id" class="ctl" :class="{ on: cur === b.id }" tabindex="0" role="button" :aria-label="b.label" @click="pick(b.id)" @keydown="key($event, b.id)">
          <rect class="b" :x="b.x" :y="b.y" :width="b.w" :height="b.h" rx="6" :fill="lit(b) ? '#3b3b42' : '#2a2a2f'" stroke="#44444b" stroke-width="1.5" />
          <text :x="b.x + b.w / 2" :y="b.y + b.h / 2 + 5" text-anchor="middle" :fill="lit(b) ? '#ffffff' : '#d8d6d0'" font-weight="600" :font-size="b.label.length > 9 ? 13 : 15">{{ b.label }}</text>
        </g>
        <g v-for="p in pads" :key="p.id" class="ctl" :class="{ on: cur === p.id }" tabindex="0" role="button" :aria-label="`Pad ${p.n}`" @click="pick(p.id)" @keydown="key($event, p.id)">
          <rect class="b" :x="p.x" :y="p.y" :width="p.w" :height="p.h" rx="10" :fill="padFill(p)" stroke="#4a4a52" stroke-width="1.5" />
          <text :x="p.x + 10" :y="p.y + 24" :fill="padInk(p)" font-weight="700" font-size="17">{{ p.n }}</text>
          <text :x="p.x + 10" :y="p.y + p.h - 12" :fill="padInk(p)" font-size="13" opacity=".85">{{ SP[p.n! - 1] }}</text>
        </g>
      </svg>
    </div>
    <aside class="cm-info" aria-live="polite">
      <span class="cm-kind">{{ sel.kind }}</span>
      <h3>{{ title }}</h3>
      <p>{{ sel.fn }}</p>
      <p v-if="sel.sh" class="cm-shift"><b>With SHIFT:</b> {{ sel.sh }}</p>
      <label class="cm-toggle"><input v-model="shift" type="checkbox" /> Hold SHIFT</label>
      <p class="cm-hint">Every button can also be rebound on the app’s Mapping page.</p>
    </aside>
  </div>
</template>

<style scoped>
.cm { display: grid; gap: 16px; margin: 24px 0; }
@media (min-width: 1700px) { .cm { grid-template-columns: minmax(0, 1fr) 280px; align-items: start; } }
.cm-device { overflow-x: auto; border-radius: 18px; }
.cm-device svg { display: block; width: 100%; min-width: 720px; height: auto; font-family: "Barlow Semi Condensed", sans-serif; }
.ctl { cursor: pointer; outline: none; }
.ctl:hover .b, .ctl:focus-visible .b { stroke: #f5a524; stroke-width: 2.5; }
.ctl.on .b { stroke: #f5a524; stroke-width: 3; }
.cm-info { background: var(--vp-c-bg-soft); border: 1px solid var(--vp-c-divider); border-radius: 14px; padding: 16px 18px; }
.cm-info h3 { margin: 6px 0 6px; font-size: 22px; border: 0; padding: 0; }
.cm-info p { margin: 0 0 10px; line-height: 1.5; }
.cm-kind { font: 600 12px/1 "Barlow Semi Condensed", sans-serif; background: #202024; color: #f1efe9; border-radius: 5px; padding: 3px 7px; }
.cm-shift { border-top: 1px solid var(--vp-c-divider); padding-top: 10px; color: var(--vp-c-text-2); }
.cm-toggle { display: flex; align-items: center; gap: 8px; font-weight: 600; cursor: pointer; margin-top: 6px; }
.cm-toggle input { width: 18px; height: 18px; accent-color: #f5a524; }
.cm-hint { font-size: 14px; color: var(--vp-c-text-2); margin-top: 8px !important; }
</style>
