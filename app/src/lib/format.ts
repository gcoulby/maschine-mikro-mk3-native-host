import type { KeyboardEvent as ReactKeyboardEvent } from "react";
import type { Action } from "./types";

const NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/** MIDI note name, DAW convention 60 = C3. */
export function noteName(n: number): string {
  return `${NOTE_NAMES[n % 12]}${Math.floor(n / 12) - 2}`;
}

const SPECIAL: Record<string, string> = {
  note_repeat: "Note Repeat",
  fixed_vel: "Fixed Vel",
  pad_mode: "Pad Mode",
  encoder_push: "Encoder Push",
  encoder_touch: "Encoder Touch",
  encoder_cw: "Encoder ↻",
  encoder_ccw: "Encoder ↺",
  favorites: "Favorites",
};

export function label(name: string): string {
  return SPECIAL[name] ?? name.replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());
}

/** Bit test on the 48-bit mask without 32-bit JS bitwise truncation. */
export function bitSet(mask: number, bit: number): boolean {
  return Math.floor(mask / 2 ** bit) % 2 === 1;
}

/** Pad idx (row-major from top-left) -> pad number 1..16 (bottom-left first). */
export function padNumber(idx: number): number {
  return (3 - Math.floor(idx / 4)) * 4 + (idx % 4) + 1;
}

/** Functional groups for display (names from docs/protocol.md 3.1a). */
export const BUTTON_GROUPS: { title: string; items: string[] }[] = [
  { title: "Browse", items: ["maschine", "favorites", "search"] },
  { title: "Mix", items: ["volume", "swing", "tempo"] },
  { title: "Edit", items: ["plugin", "sample", "left", "right"] },
  { title: "Strip", items: ["pitch", "mod", "perform", "notes"] },
  { title: "Transport", items: ["restart", "erase", "tap", "follow", "play", "rec", "stop", "shift"] },
  { title: "Workflow", items: ["group", "auto", "lock", "note_repeat"] },
  { title: "Pad modes", items: ["fixed_vel", "pad_mode", "keyboard", "chords", "step"] },
  { title: "Pad functions", items: ["scene", "pattern", "events", "variation", "duplicate", "select", "solo", "mute"] },
  { title: "Encoder", items: ["encoder_push", "encoder_touch"] },
];


/** Pad colour palette by index (protocol.md 3.2; swatches approximate). */
export const PAD_COLOURS: { name: string; css: string }[] = [
  { name: "White", css: "#e5e5e5" },
  { name: "Red", css: "#ff2d2d" },
  { name: "Orange", css: "#ff5a2a" },
  { name: "Light orange", css: "#ff8a5a" },
  { name: "Warm yellow", css: "#ffb070" },
  { name: "Yellow", css: "#f2d58a" },
  { name: "Lime", css: "#d8e0a0" },
  { name: "Green", css: "#5fe0a0" },
  { name: "Mint", css: "#7fd8e8" },
  { name: "Cyan", css: "#6fb8ff" },
  { name: "Turquoise", css: "#4f8aff" },
  { name: "Blue", css: "#3a5cff" },
  { name: "Plum", css: "#6a5aff" },
  { name: "Violet", css: "#a04aff" },
  { name: "Purple", css: "#d84aff" },
  { name: "Magenta", css: "#ff4ad8" },
  { name: "Dark orange", css: "#c8501a" },
];

/** Short summary of a binding, for labels under controls. */
export function describeAction(a: Action | undefined): string {
  if (!a) return "";
  switch (a.type) {
    case "key":
      return a.keys || "key?";
    case "cc":
      return `CC ${a.cc}`;
    case "note":
      return noteName(a.note);
    case "maschine":
      return "◆";
  }
}

const CODE_NAMES: Record<string, string> = {
  Space: "Space", Enter: "Enter", NumpadEnter: "Enter", Tab: "Tab", Escape: "Esc", Backspace: "Backspace",
  Delete: "Delete", Insert: "Insert", Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown",
  ArrowLeft: "Left", ArrowRight: "Right", ArrowUp: "Up", ArrowDown: "Down",
  Minus: "Minus", Equal: "Equals", Comma: "Comma", Period: "Period", Slash: "Slash", Semicolon: "Semicolon",
  Quote: "Quote", BracketLeft: "LBracket", BracketRight: "RBracket", Backslash: "Backslash", Backquote: "Backquote",
  MediaPlayPause: "MediaPlayPause", MediaTrackNext: "MediaNext", MediaTrackPrevious: "MediaPrev", MediaStop: "MediaStop",
  AudioVolumeUp: "VolumeUp", AudioVolumeDown: "VolumeDown", AudioVolumeMute: "VolumeMute",
};

/**
 * Turn a keydown into a combo string the backend accepts (core/src/keys.rs).
 * Returns null while only modifiers are held, or for keys we can't send.
 */
export function comboFromEvent(e: KeyboardEvent | ReactKeyboardEvent): string | null {
  const c = e.code;
  let key: string | undefined;
  if (/^Key[A-Z]$/.test(c)) key = c.slice(3);
  else if (/^Digit\d$/.test(c)) key = c.slice(5);
  else if (/^Numpad\d$/.test(c)) key = c;
  else if (/^F\d{1,2}$/.test(c)) key = c;
  else key = CODE_NAMES[c];
  if (!key) return null;
  const mods = [e.ctrlKey && "Ctrl", e.shiftKey && "Shift", e.altKey && "Alt", e.metaKey && "Win"].filter(Boolean);
  return [...mods, key].join("+");
}
