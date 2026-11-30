// Captures every app screen with demo data, for docs and videos.
//   node tools/screenshots.mjs [outDir] [--theme dark|light|both]
// 1. Dumps demo state from the real engine (core/examples/ui_snapshot.rs).
// 2. Serves app/screenshots.html (mock backend + the normal UI) with Vite on port 1430.
// 3. Screenshots each scene with headless Microsoft Edge.
import { spawn, execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync, existsSync } from "node:fs";
import { resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const app = resolve(root, "app");
const args = process.argv.slice(2);
const out = resolve(args.find((a) => !a.startsWith("--")) ?? resolve(root, "docs/screenshots"));
const themeArg = args.includes("--theme") ? args[args.indexOf("--theme") + 1] : "dark";
const themes = themeArg === "both" ? ["dark", "light"] : [themeArg];
const edge = ["C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", "C:/Program Files/Microsoft/Edge/Application/msedge.exe"].find(existsSync);
if (!edge) throw new Error("Microsoft Edge not found");

const json = execFileSync("cargo", ["run", "-q", "-p", "mikro-core", "--example", "ui_snapshot"], { cwd: app, maxBuffer: 64 << 20 });
writeFileSync(resolve(app, "src/screenshots/demo.json"), json);
const scenes = Object.keys(JSON.parse(json).scenes);

const port = 1430;
const vite = spawn("pnpm", ["exec", "vite", "--port", String(port), "--strictPort"], { cwd: app, shell: true, stdio: "ignore" });
const kill = () => {
  try {
    execFileSync("taskkill", ["/pid", String(vite.pid), "/T", "/F"], { stdio: "ignore" });
  } catch {}
};
process.on("exit", kill);
for (let i = 0; ; i++) {
  try {
    if ((await fetch(`http://localhost:${port}/screenshots.html`)).ok) break;
  } catch {}
  if (i > 100) throw new Error("vite did not start");
  await new Promise((r) => setTimeout(r, 200));
}

mkdirSync(out, { recursive: true });
const profile = resolve(out, ".edge-profile");
for (const theme of themes) {
  for (const s of scenes) {
    const file = resolve(out, themes.length > 1 ? `${s}-${theme}.png` : `${s}.png`);
    execFileSync(edge, [
      "--headless=new", "--disable-gpu", "--hide-scrollbars", `--user-data-dir=${profile}`,
      `--window-size=1280,${s.endsWith("-full") ? 1460 : 840}`, "--force-device-scale-factor=2", "--virtual-time-budget=4000",
      `--screenshot=${file}`, `http://localhost:${port}/screenshots.html?scene=${s}&theme=${theme}`,
    ], { stdio: "ignore" });
    console.log(file);
  }
}
kill();
process.exit(0);
