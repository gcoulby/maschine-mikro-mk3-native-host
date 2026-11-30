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
