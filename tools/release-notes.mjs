// Prints the CHANGELOG.md section for a version (default: the root package.json version).
import { readFileSync } from "node:fs";

const root = new URL("../", import.meta.url);
const v = process.argv[2] ?? JSON.parse(readFileSync(new URL("package.json", root), "utf8")).version;
const lines = readFileSync(new URL("CHANGELOG.md", root), "utf8").split(/\r?\n/);
const start = lines.findIndex((l) => l.trim() === `## ${v}`);
let out = [];
if (start >= 0) {
  for (const l of lines.slice(start + 1)) {
    if (l.startsWith("## ")) break;
    out.push(l);
  }
}
console.log(out.join("\n").trim());
