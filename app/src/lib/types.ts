// Mirrors of the Rust types in core/src (config.rs, runtime.rs, device.rs).

export type Action =
  | { type: "key"; keys: string }
  | { type: "cc"; cc: number; on: number; off: number | null }
  | { type: "note"; note: number; velocity: number };

export type StripMode = "off" | "pitch_bend" | "cc";
export type EncoderMode = "off" | "cc_relative" | "bindings";

export interface Config {
  midi: { port: string; channel: number };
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
  strip: { mode: StripMode; cc: number };
  encoder: { mode: EncoderMode; cc: number };
  leds: {
    button_off: number;
    button_bound: number;
    button_on: number;
    pad_idle: number;
    pad_levels: number[];
    strip_on: number;
    strip_idle: number;
  };
  bindings: Record<string, Action>;
  bindings_shift: Record<string, Action>;
}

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

export interface Snapshot {
  buttons: number; // 48-bit mask
  pads: number[]; // by pad idx (row-major from top-left)
  pads_on: boolean[];
  strip: number; // 0 = released, 1..200
  encoder: number;
  shift: boolean;
  last_hit: LastHit | null;
}

export interface LastHit {
  pad: number; // 1..16
  peak: number; // raw 0..4095
  velocity: number;
  note: number;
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
  | { kind: "config_changed" };

export interface Controls {
  buttons: string[];
  bindable: string[];
}
