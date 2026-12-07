// Generates every app icon (src-tauri/icons/*) and the web favicon from icon/CallaTuneIcon.png.
import { existsSync, copyFileSync, mkdirSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const src = resolve(root, "icon", "CallaTuneIcon.png");

if (!existsSync(src)) {
  console.warn("[icon] icon/CallaTuneIcon.png not found - keeping the existing icons.");
  process.exit(0);
}

const r = spawnSync("npx", ["tauri", "icon", src], { cwd: root, stdio: "inherit", shell: true });
if (r.status !== 0) process.exit(r.status ?? 1);

mkdirSync(resolve(root, "public"), { recursive: true });
copyFileSync(src, resolve(root, "public", "icon.png"));
console.log("[icon] icons generated from icon/CallaTuneIcon.png");
