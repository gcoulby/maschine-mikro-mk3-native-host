import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { About, Config, Controls, PerformCmd, Session, StatusInfo, UiEvent } from "./types";

export interface MusicTables {
  scales: string[];
  chords_chromatic: string[];
  chords_scale: string[];
  chord_sets: string[];
  rates: string[];
  grids: string[];
}

export const api = {
  status: () => invoke<StatusInfo>("get_status"),
  config: () => invoke<Config>("get_config"),
  defaultConfig: () => invoke<Config>("default_config"),
  saveConfig: (config: Config) => invoke<{ config: Config; warnings: string[] }>("save_config", { config }),
  midiPorts: () => invoke<string[]>("list_midi_ports"),
  checkKeys: (combo: string) => invoke<void>("check_keys", { combo }),
  controls: () => invoke<Controls>("controls"),
  about: () => invoke<About>("about"),
  revealConfig: () => invoke<void>("reveal_config"),
  testMidi: () => invoke<void>("test_midi"),
  session: () => invoke<Session>("get_session"),
  perform: (cmd: PerformCmd) => invoke<void>("perform", { cmd }),
  music: () => invoke<MusicTables>("music_tables"),
  ledTest: (base: number | null, bright = 3) => invoke<void>("led_test", { base, bright }),
};

export function onMikroEvent(cb: (e: UiEvent) => void): Promise<UnlistenFn> {
  return listen<UiEvent>("mikro", (e) => cb(e.payload));
}
