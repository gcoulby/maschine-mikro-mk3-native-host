import { useCallback, useEffect, useRef, useState } from "react";
import { api, onMikroEvent, type MusicTables } from "@/lib/api";
import type { Config, Controls, PerformCmd, Session, Snapshot, StatusInfo } from "@/lib/types";

export interface LogEntry {
  id: number;
  time: string;
  text: string;
}

export type SaveState = "saved" | "pending" | "error";

const EMPTY_SNAPSHOT: Snapshot = {
  buttons: 0,
  pads: Array(16).fill(0),
  pads_on: Array(16).fill(false),
  strip: 0,
  encoder: 0,
  shift: false,
  last_hit: null,
  transport: null,
};

/** Wait this long after the last edit before writing the config. */
const SAVE_DELAY_MS = 350;

/**
 * Live device state plus the config. Edits apply on their own: each change is
 * sent to the engine (and written to disk) shortly after you stop typing, so
 * you can try a mapping on the hardware straight away.
 */
export function useMikro() {
  const [status, setStatus] = useState<StatusInfo | null>(null);
  const [snapshot, setSnapshot] = useState<Snapshot>(EMPTY_SNAPSHOT);
  const [log, setLog] = useState<LogEntry[]>([]);
  const [config, setConfig] = useState<Config | null>(null);
  const [controls, setControls] = useState<Controls | null>(null);
  const [session, setSession] = useState<Session | null>(null);
  const [music, setMusic] = useState<MusicTables | null>(null);
  const [saveState, setSaveState] = useState<SaveState>("saved");
  const [saveError, setSaveError] = useState<string | null>(null);
  const logId = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const editSeq = useRef(0);
  const latest = useRef<Config | null>(null);

  const reloadConfig = useCallback(async () => {
    const c = await api.config();
    latest.current = c;
    setConfig(c);
  }, []);

  const flush = useCallback(async () => {
    timer.current = null;
    const c = latest.current;
    if (!c) return;
    const seq = editSeq.current;
    try {
      const r = await api.saveConfig(c);
      // Take the sanitized copy only if nothing was edited meanwhile.
      if (seq === editSeq.current) {
        latest.current = r.config;
        setConfig(r.config);
        setSaveState("saved");
      }
      setSaveError(null);
    } catch (e) {
      setSaveError(String(e));
      setSaveState("error");
    }
  }, []);

  useEffect(() => {
    api.status().then(setStatus);
    api.controls().then(setControls);
    api.session().then(setSession);
    api.music().then(setMusic);
    reloadConfig();
    const un = onMikroEvent((e) => {
      switch (e.kind) {
        case "status": {
          const { kind: _k, ...s } = e;
          setStatus(s);
          break;
        }
        case "snapshot": {
          const { kind: _k, ...s } = e;
          setSnapshot(s);
          break;
        }
        case "log":
          setLog((l) =>
            [{ id: ++logId.current, time: new Date().toLocaleTimeString(), text: e.text }, ...l].slice(0, 200),
          );
          break;
        case "session": {
          const { kind: _k, ...s } = e;
          setSession(s);
          break;
        }
        case "config_changed":
          // Edited by hand on disk. A pending UI edit wins; otherwise take it.
          if (!timer.current) reloadConfig();
          break;
      }
    });
    return () => {
      un.then((f) => f());
    };
  }, [reloadConfig]);

  const replace = useCallback(
    (next: Config) => {
      editSeq.current++;
      latest.current = next;
      setConfig(next);
      setSaveState("pending");
      if (timer.current) clearTimeout(timer.current);
      timer.current = setTimeout(flush, SAVE_DELAY_MS);
    },
    [flush],
  );

  const update = useCallback(
    (fn: (c: Config) => void) => {
      if (!latest.current) return;
      const next = structuredClone(latest.current);
      fn(next);
      replace(next);
    },
    [replace],
  );

  const resetDefaults = useCallback(async () => replace(await api.defaultConfig()), [replace]);

  return {
    status,
    snapshot,
    log,
    clearLog: () => setLog([]),
    config,
    controls,
    session,
    music,
    perform: (cmd: PerformCmd) => api.perform(cmd),
    saveState,
    saveError,
    update,
    resetDefaults,
  };
}

export type Mikro = ReturnType<typeof useMikro>;
