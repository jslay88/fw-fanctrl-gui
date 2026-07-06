#!/usr/bin/env node
/**
 * Bump the project version across package.json, tauri.conf.json, and
 * Cargo.toml (plus lockfiles), then print the follow-up release commands.
 *
 * Usage: npm run bump -- <semver>   e.g. npm run bump -- 0.2.0
 */
import { execSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";

const version = process.argv[2];
if (!version || !/^\d+\.\d+\.\d+(-[0-9A-Za-z-.]+)?$/.test(version)) {
  console.error("Usage: npm run bump -- <semver>  (e.g. 0.2.0)");
  process.exit(1);
}

const updateJson = (path) => {
  const data = JSON.parse(readFileSync(path, "utf8"));
  data.version = version;
  writeFileSync(path, `${JSON.stringify(data, null, 2)}\n`);
  console.log(`updated ${path}`);
};

updateJson("package.json");
updateJson("src-tauri/tauri.conf.json");

const cargoPath = "src-tauri/Cargo.toml";
const cargo = readFileSync(cargoPath, "utf8");
writeFileSync(cargoPath, cargo.replace(/^version = ".*"$/m, `version = "${version}"`));
console.log(`updated ${cargoPath}`);

execSync("npx prettier --write package.json src-tauri/tauri.conf.json", {
  stdio: "inherit",
});
execSync("npm install --package-lock-only", { stdio: "inherit" });
execSync("cargo update --package fw-fanctrl-gui --manifest-path src-tauri/Cargo.toml", {
  stdio: "inherit",
});

console.log(`
Version bumped to ${version}. To release:

  git add -A && git commit -m "Release v${version}"
  git tag -s v${version} -m "v${version}"
  git push origin main v${version}
`);
