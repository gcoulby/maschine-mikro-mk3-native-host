// Screenshot harness: stands in for the Tauri backend with demo state rendered by the real
// engine (core/examples/ui_snapshot.rs -> demo.json), then loads the normal app.
// Open /screenshots.html?scene=<name>&theme=dark|light under `pnpm dev`. See tools/screenshots.mjs.
import demo from "./demo.json";

type Scene = { page: string; session: unknown; snapshot: Record<string, unknown> };
const q = new URLSearchParams(location.search);
const scenes = demo.scenes as Record<string, Scene>;
const scene = scenes[q.get("scene") ?? "overview"] ?? scenes.overview;
const dark = (q.get("theme") ?? "dark") === "dark";

// Follow the requested theme instead of the OS.
const realMatch = window.matchMedia.bind(window);
window.matchMedia = (query: string) =>
  query.includes("prefers-color-scheme")
    ? ({ matches: query.includes("dark") === dark, media: query, addEventListener() {}, removeEventListener() {} } as unknown as MediaQueryList)
    : realMatch(query);

try {
  localStorage.setItem("mikro.page", scene.page);
} catch {
  /* ignore */
}

const callbacks = new Map<number, (e: unknown) => void>();
let nextId = 1;
const emit = (payload: unknown) => callbacks.forEach((cb) => cb({ event: "mikro", id: 0, payload }));

const LOG = ["PLAY", "SCENE 1", "GROUP A: PATTERN 1", "STEP 10 NOTE: D#1", "+12: PAD TRANSPOSE", "UNDO"];

const results: Record<string, unknown> = {
  get_status: demo.status,
  get_config: demo.config,
  default_config: demo.default_config,
  list_midi_ports: demo.ports,
  controls: demo.controls,
  about: demo.about,
  get_session: scene.session,
  music_tables: demo.music,
  "plugin:updater|check": null,
};

(window as unknown as { __MIKRO_DEMO__: boolean }).__MIKRO_DEMO__ = true;
(window as unknown as Record<string, unknown>).__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
(window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
  metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
  transformCallback(cb: (e: unknown) => void) {
    const id = nextId++;
    callbacks.set(id, cb);
    return id;
  },
  unregisterCallback(id: number) {
    callbacks.delete(id);
  },
  convertFileSrc: (p: string) => p,
  async invoke(cmd: string, args: Record<string, unknown>) {
    if (cmd === "plugin:event|listen") return args.handler;
    if (cmd === "plugin:event|unlisten") {
      callbacks.delete(args.eventId as number);
      return;
    }
    if (cmd === "save_config") return { config: args.config, warnings: [] };
    return results[cmd];
  },
};

// After StrictMode's double mount has settled, so each line arrives once.
setTimeout(() => {
  emit({ kind: "status", ...demo.status });
  LOG.forEach((text) => emit({ kind: "log", text }));
}, 400);
setInterval(() => emit({ kind: "snapshot", ...scene.snapshot }), 100);

await import("../main");
