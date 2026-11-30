// Copies the root package.json version (set by `changeset version`) into the app:
// app/package.json, app/src-tauri/tauri.conf.json and the Cargo workspace version.
import { readFileSync, writeFileSync } from "node:fs";

const root = new URL("../", import.meta.url);
const read = (f) => readFileSync(new URL(f, root), "utf8");
const v = JSON.parse(read("package.json")).version;

for (const f of ["app/package.json", "app/src-tauri/tauri.conf.json"]) {
  const j = JSON.parse(read(f));
  j.version = v;
  writeFileSync(new URL(f, root), JSON.stringify(j, null, 2) + "\n");
}
const cargo = read("app/Cargo.toml");
const next = cargo.replace(/(\[workspace\.package\][^\[]*?\nversion = ")[^"]*(")/, `$1${v}$2`);
if (next === cargo && !cargo.includes(`version = "${v}"`)) throw new Error("workspace version not found in app/Cargo.toml");
writeFileSync(new URL("app/Cargo.toml", root), next);
console.log(`version ${v}`);
