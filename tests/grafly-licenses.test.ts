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
  writeFileSync(join(dir, "LICENSE"), "   ");
  assert.notEqual(check(root).status, 0);
  writeFileSync(join(dir, "LICENSE"), "fixture license");
  assert.equal(check(root).status, 0);
  assert.match(readFileSync(join(root, "NPM-LICENSES.txt"), "utf8"), /node_modules\/example@1\.0\.0 \(MIT\)/);
  writeFileSync(join(dir, "package.json"), JSON.stringify({ version: "2.0.0", license: "MIT" }));
  assert.notEqual(check(root).status, 0);
});

test("standardwebhooks fallback accepts only the Svix MIT library license, never Apache-2.0", () => {
  const root = mkdtempSync(join(tmpdir(), "o-grafly-stdwh-"));
  const dir = join(root, "node_modules", "standardwebhooks");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(root, "package-lock.json"), JSON.stringify({
    packages: { "": {}, "node_modules/standardwebhooks": { version: "1.1.1", license: "MIT" } },
  }));
  writeFileSync(join(dir, "package.json"), JSON.stringify({ version: "1.1.1", license: "MIT" }));

  assert.notEqual(check(root).status, 0);
  writeFileSync(join(root, "STANDARD-WEBHOOKS-UPSTREAM-LICENSE.txt"), "Apache License\nVersion 2.0, January 2004\n");
  assert.notEqual(check(root).status, 0);
  writeFileSync(join(root, "STANDARD-WEBHOOKS-UPSTREAM-LICENSE.txt"), "The MIT License\nPermission is hereby granted, free of charge\n");
  assert.notEqual(check(root).status, 0);
  writeFileSync(
    join(root, "STANDARD-WEBHOOKS-UPSTREAM-LICENSE.txt"),
    "The MIT License\n\nCopyright (c) 2023 Svix (https://www.svix.com)\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n",
  );
  assert.equal(check(root).status, 0);
  assert.match(
    readFileSync(join(root, "NPM-LICENSES.txt"), "utf8"),
    /node_modules\/standardwebhooks@1\.1\.1 \(MIT\): \.\.\/\.\.\/STANDARD-WEBHOOKS-UPSTREAM-LICENSE\.txt \(upstream\)/,
  );
});

test("bundled Grafly lock cannot select a path outside node_modules", () => {
  const { root } = fixture();
  writeFileSync(join(root, "package-lock.json"), JSON.stringify({ packages: { "../outside": { version: "1", license: "MIT" } } }));
  assert.notEqual(check(root).status, 0);
});
