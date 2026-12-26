#!/usr/bin/env node
// installs the newest libmpv of magnolia-org/mpv into src-tauri/libs/mpv. usage: [linux|macos|windows|all]
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const target = resolve(dirname(dirname(fileURLToPath(import.meta.url))), "src-tauri/libs/mpv");
const newestRelease = "https://api.github.com/repos/magnolia-org/mpv/releases/latest";

const bundles = {
  linux: { suffix: "-linux-x86_64.tar.gz", libraries: ["libmpv.so.2", "libvulkan.so.1"] },
  macos: { suffix: "-macos-arm64.tar.gz", libraries: ["libmpv.2.dylib"] },
  windows: { suffix: "-windows-x86_64.tar.gz", libraries: ["libmpv-2.dll", "mpv.lib"] },
};

async function download(url, headers = {}) {
  const response = await fetch(url, { headers });
  if (!response.ok) throw new Error(`${url} answered ${response.status} ${response.statusText}`);
  return Buffer.from(await response.arrayBuffer());
}

function findAsset(release, suffix) {
  const asset = release.assets.find(({ name }) => name.endsWith(suffix));
  if (!asset) throw new Error(`release ${release.tag_name} has no *${suffix}`);
  return asset;
}

async function install(release, { suffix, libraries }) {
  const { name, browser_download_url: url } = findAsset(release, suffix);
  const checksum = findAsset(release, `${suffix}.sha256`).browser_download_url;
  const [archive, published] = await Promise.all([download(url), download(checksum)]);
  const expected = published.toString("utf8").trim().split(/\s+/)[0];
  const actual = createHash("sha256").update(archive).digest("hex");
  if (actual !== expected) throw new Error(`${name} has the checksum ${actual} instead of ${expected}`);

  const folder = mkdtempSync(resolve(tmpdir(), "magnolia-mpv-"));
  try {
    writeFileSync(resolve(folder, name), archive);
    // a relative path, since tar takes the colon of a windows path for a remote host
    const { status } = spawnSync("tar", ["-xzf", name, "--strip-components=1"], { cwd: folder, stdio: "inherit" });
    if (status !== 0) throw new Error(`${name} couldn't be extracted`);
    mkdirSync(target, { recursive: true });
    for (const library of libraries) {
      // macos kills whatever loads a signed library that was overwritten
      rmSync(resolve(target, library), { force: true });
      copyFileSync(resolve(folder, library), resolve(target, library));
    }
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
  console.log(`installed ${libraries.join(" and ")} of release ${release.tag_name}`);
}

const thisPlatform = { darwin: "macos", linux: "linux", win32: "windows" }[process.platform];
const wanted = process.argv[2] ?? thisPlatform;
const platforms = wanted === "all" ? Object.keys(bundles) : [wanted];
const unknown = platforms.find((platform) => !bundles[platform]);
if (unknown) throw new Error(`there is no libmpv for ${unknown}`);

// without a token github only answers a few requests per hour
const token = process.env.GITHUB_TOKEN;
const release = JSON.parse(await download(newestRelease, token ? { Authorization: `Bearer ${token}` } : {}));
for (const platform of platforms) await install(release, bundles[platform]);
