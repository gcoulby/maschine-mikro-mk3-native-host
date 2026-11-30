// Mirrors of the Rust types in core/src (config.rs, session.rs, perform.rs, runtime.rs).

export type Action =
  | { type: "key"; keys: string }
  | { type: "cc"; cc: number; on: number; off: number | null }
  | { type: "note"; note: number; velocity: number }
  | { type: "maschine" };

export type EncoderMode = "off" | "maschine" | "cc_relative" | "bindings";
export type Routing = "split" | "per_sound" | "per_group";

export interface Config {
  version: number;
  midi: { port: string; channel: number; routing: Routing };
  transport: {
    send_clock: boolean;
    send_start_stop: boolean;
    metronome_channel: number;
    metronome_note: number;
    record_quantize: boolean;
  };
  control: { ccs: number[]; macro_ccs: number[] };
  pads: {
    notes: number[];
    on_threshold: number;
    off_threshold: number;
    velocity_curve: number;
    velocity_min: number;
    velocity_max: number;
    velocity_window_ms: number;
    aftertouch: boolean;
  };
  strip: { mod_cc: number; perform_cc: number };
  encoder: { mode: EncoderMode; cc: number };
  leds: {
    button_off: number;
    button_bound: number;
    button_on: number;
    pad_idle: number;
    group_colours: number[];
    pad_brightness: number[];
    pad_levels: number[];
    strip_on: number;
    strip_idle: number;
  };
  bindings: Record<string, Action>;
  bindings_shift: Record<string, Action>;
}

export type PadMode = "pad" | "keyboard" | "chords" | "step";
export type StripFn = "off" | "pitch" | "mod" | "perform" | "notes";
export type ChordMode = "harmonizer" | "chord_set";
export type ArpType = "up" | "down" | "up_down" | "played" | "chord" | "random";

export interface NoteEvent {
  tick: number;
  len: number;
  sound: number;
  note?: number;
  vel: number;
  keys?: boolean;
}

export interface Pattern {
  length: number;
  events: NoteEvent[];
  auto?: { tick: number; ch: number; cc: number; value: number }[];
}

export interface Group {
  channel: number;
  keys_channel: number;
  pattern: number;
  patterns: Pattern[];
  selected_sound: number;
  mutes: boolean[];
  solos: boolean[];
  muted: boolean;
  soloed: boolean;
}

export interface Session {
  mode: PadMode;
  fixed_vel: boolean;
  fixed_velocity: number;
  sixteen_vel: boolean;
  pad_transpose: number;
  root: number;
  scale: number;
  chord_mode: ChordMode;
  chord_type: number;
  chord_set: number;
  chord_position: number;
  chord_auto: boolean;
  repeat_rate: number;
  arp_type: ArpType;
  bpm: number;
  swing: number;
  strip: StripFn;
  metronome: boolean;
  follow: boolean;
  step_grid: number;
  step_page: number;
  step_edit: boolean;
  volume: number;
  controls: number[][];
  humanize: number;
  random: number;
  group: number;
  groups: Group[];
  scenes: (number[] | null)[];
  scene: number | null;
}

export type PadFn = "select" | "mute" | "solo" | "pattern" | "scene" | "duplicate" | "events" | "variation";

export interface PerformView {
  playing: boolean;
  recording: boolean;
  count_in: boolean;
  position: number | null;
  step: number | null;
  pad_fn: PadFn | null;
  quick: "volume" | "swing" | "tempo" | null;
  note_repeat: boolean;
  erase: boolean;
  group_held: boolean;
  control: number | null;
  lock: boolean;
  midi_mode: boolean;
  /** 128 x 4 bytes, page format, bit 0 = top, 1 = lit. */
  screen: number[];
  /** Note each pad (sound 0..15) plays now, transpose included. */
  pad_labels: string[];
}

export type PerformCmd =
  | { cmd: "set_mode"; value: PadMode }
  | { cmd: "set_root"; value: number }
  | { cmd: "set_scale"; value: number }
  | { cmd: "set_chord_mode"; value: ChordMode }
  | { cmd: "set_chord_type"; value: number }
  | { cmd: "set_chord_set"; value: number }
  | { cmd: "set_position"; value: number }
  | { cmd: "set_chord_auto"; value: boolean }
  | { cmd: "set_bpm"; value: number }
  | { cmd: "set_swing"; value: number }
  | { cmd: "set_fixed_vel"; value: boolean }
  | { cmd: "set_fixed_velocity"; value: number }
  | { cmd: "set_repeat_rate"; value: number }
  | { cmd: "set_arp_type"; value: ArpType }
  | { cmd: "set_strip"; value: StripFn }
  | { cmd: "set_metronome"; value: boolean }
  | { cmd: "set_follow"; value: boolean }
  | { cmd: "set_step_edit"; value: boolean }
  | { cmd: "set_grid"; value: number }
  | { cmd: "set_length"; value: number }
  | { cmd: "set_transpose"; value: number }
  | { cmd: "set_humanize"; value: number }
  | { cmd: "set_random"; value: number }
  | { cmd: "set_control"; value: { bank: number; index: number; value: number } }
  | { cmd: "set_group_channels"; value: { group: number; channel: number; keys_channel: number } }
  | { cmd: "select_sound"; value: number }
  | { cmd: "select_pattern"; value: number }
  | { cmd: "select_group"; value: number }
  | { cmd: "select_scene"; value: number }
  | { cmd: "clear_scene"; value: number }
  | { cmd: "toggle_step"; value: { sound: number; step: number } }
  | { cmd: "toggle_mute"; value: number }
  | { cmd: "toggle_solo"; value: number }
  | { cmd: "toggle_group_mute"; value: number }
  | { cmd: "toggle_group_solo"; value: number }
  | { cmd: "play" }
  | { cmd: "stop" }
  | { cmd: "record" }
  | { cmd: "restart" }
  | { cmd: "clear_pattern" }
  | { cmd: "clear_auto" }
  | { cmd: "undo" }
  | { cmd: "redo" };

export type DeviceStatus =
  | { state: "searching" }
  | { state: "connected"; serial: string }
  | { state: "busy"; error: string };

export interface StatusInfo {
  device: DeviceStatus;
  midi_port: string | null;
  midi_error: string | null;
  ni_apps: string[];
  config_path: string;
  config_warnings: string[];
  /** Key output paused because this window has focus. */
  keys_paused: boolean;
}

export interface LastHit {
  pad: number; // 1..16
  peak: number; // raw 0..4095
  velocity: number;
}

export interface Snapshot {
  buttons: number; // 48-bit mask
  pads: number[]; // by pad idx (row-major from top-left)
  pads_on: boolean[];
  strip: number; // 0 = released, 1..200
  encoder: number;
  shift: boolean;
  last_hit: LastHit | null;
  transport: PerformView | null;
}

export interface About {
  version: string;
  tauri: string;
  config_path: string;
}

export type UiEvent =
  | ({ kind: "status" } & StatusInfo)
  | ({ kind: "snapshot" } & Snapshot)
  | { kind: "log"; text: string }
  | { kind: "config_changed" }
  | ({ kind: "session" } & Session);

export interface Controls {
  buttons: string[];
  bindable: string[];
  /** [name, description] of controls with a Maschine function. */
  maschine: [string, string][];
}
