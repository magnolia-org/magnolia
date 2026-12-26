#!/usr/bin/env node
// runs the tauri cli with libmpv where the app and the bundler find it
import { spawn, spawnSync } from "node:child_process";
import { delimiter, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const libs = resolve(root, "src-tauri/libs/mpv");
const isWindows = process.platform === "win32";

if (spawnSync("cargo", ["--version"], { stdio: "ignore" }).status !== 0) {
  console.error("cargo is missing. install rust first: https://rustup.rs/");
  process.exit(1);
}

const env = { ...process.env };
if (isWindows) {
  // it can be called Path, and only one of them counts
  const key = Object.keys(env).find((name) => name.toLowerCase() === "path") ?? "PATH";
  env[key] = [libs, env[key]].filter(Boolean).join(delimiter);
}
if (process.platform === "linux") {
  env.LD_LIBRARY_PATH = [libs, env.LD_LIBRARY_PATH].filter(Boolean).join(delimiter);
  // an appimage has to leave these to the system, its graphics drivers need newer versions
  env.LINUXDEPLOY_EXCLUDED_LIBRARIES ??=
    "libwayland-client*;libwayland-server*;libxcb-randr*;libxcb-shm*;libXau*;libXdmcp*";
}

const args = process.argv.slice(2);
const child = isWindows
  ? spawn("cmd.exe", ["/d", "/s", "/c", "tauri", ...args], { env, stdio: "inherit" })
  : spawn("tauri", args, { env, stdio: "inherit" });

child.on("error", (error) => {
  console.error(`tauri couldn't be started: ${error.message}`);
  process.exit(1);
});
child.on("exit", (code, signal) => {
  if (signal) process.kill(process.pid, signal);
  else process.exit(code ?? 1);
});
