import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

function fixture() {
  const root = mkdtempSync(join(tmpdir(), "o-grafly-licenses-"));
  const dir = join(root, "node_modules", "example");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(root, "package-lock.json"), JSON.stringify({ packages: {
    "": {}, "node_modules/example": { version: "1.0.0", license: "MIT" },
    "node_modules/optional": { version: "1.0.0", license: "MIT", optional: true },
  } }));
  writeFileSync(join(dir, "package.json"), JSON.stringify({ version: "1.0.0", license: "MIT" }));
  return { root, dir };
}

function check(root: string) {
  return spawnSync(process.execPath, ["scripts/check-grafly-licenses.mjs", root], { encoding: "utf8", windowsHide: true });
}

test("bundled Grafly licenses require matching metadata and actual license text", () => {
  const { root, dir } = fixture();
  assert.notEqual(check(root).status, 0);
  writeFileSync(join(dir, "LICENSE"), "fixture license");
  assert.equal(check(root).status, 0);
  assert.match(readFileSync(join(root, "NPM-LICENSES.txt"), "utf8"), /node_modules\/example@1\.0\.0 \(MIT\)/);
  writeFileSync(join(dir, "package.json"), JSON.stringify({ version: "2.0.0", license: "MIT" }));
  assert.notEqual(check(root).status, 0);
});

test("bundled Grafly lock cannot select a path outside node_modules", () => {
  const { root } = fixture();
  writeFileSync(join(root, "package-lock.json"), JSON.stringify({ packages: { "../outside": { version: "1", license: "MIT" } } }));
  assert.notEqual(check(root).status, 0);
});
