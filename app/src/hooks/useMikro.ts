import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, onMikroEvent } from "@/lib/api";
import type { Config, Controls, Snapshot, StatusInfo } from "@/lib/types";

export interface LogEntry {
  id: number;
  time: string;
  text: string;
}

const EMPTY_SNAPSHOT: Snapshot = {
  buttons: 0,
  pads: Array(16).fill(0),
  pads_on: Array(16).fill(false),
  strip: 0,
  encoder: 0,
  shift: false,
};

/** Live device state + editable config draft. */
export function useMikro() {
  const [status, setStatus] = useState<StatusInfo | null>(null);
  const [snapshot, setSnapshot] = useState<Snapshot>(EMPTY_SNAPSHOT);
  const [log, setLog] = useState<LogEntry[]>([]);
  const [saved, setSaved] = useState<Config | null>(null);
  const [draft, setDraft] = useState<Config | null>(null);
  const [controls, setControls] = useState<Controls | null>(null);
  const [diskChanged, setDiskChanged] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const logId = useRef(0);
  const dirtyRef = useRef(false);

  const dirty = useMemo(() => JSON.stringify(saved) !== JSON.stringify(draft), [saved, draft]);
  dirtyRef.current = dirty;

  const reloadConfig = useCallback(async () => {
    const c = await api.config();
    setSaved(c);
    setDraft(c);
    setDiskChanged(false);
  }, []);

  useEffect(() => {
    api.status().then(setStatus);
    api.controls().then(setControls);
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
        case "config_changed":
          // Hand edit on disk. Don't clobber unsaved UI edits.
          if (dirtyRef.current) setDiskChanged(true);
          else reloadConfig();
          break;
      }
    });
    return () => {
      un.then((f) => f());
    };
  }, [reloadConfig]);

  const update = useCallback((fn: (c: Config) => void) => {
    setDraft((d) => {
      if (!d) return d;
      const next = structuredClone(d);
      fn(next);
      return next;
    });
  }, []);

  const save = useCallback(async () => {
    if (!draft) return;
    try {
      const r = await api.saveConfig(draft);
      setSaved(r.config);
      setDraft(r.config);
      setSaveError(null);
      setDiskChanged(false);
    } catch (e) {
      setSaveError(String(e));
    }
  }, [draft]);

  const discard = useCallback(() => setDraft(saved), [saved]);

  const resetDefaults = useCallback(async () => {
    const d = await api.defaultConfig();
    setDraft(d);
  }, []);

  return {
    status,
    snapshot,
    log,
    clearLog: () => setLog([]),
    draft,
    controls,
    dirty,
    diskChanged,
    saveError,
    update,
    save,
    discard,
    reloadConfig,
    resetDefaults,
  };
}

export type Mikro = ReturnType<typeof useMikro>;
