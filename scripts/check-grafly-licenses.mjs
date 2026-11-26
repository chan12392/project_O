// The pinned npm lock and the shipped files must agree; keep license texts with their packages.
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join, resolve, sep } from "node:path";

const root = resolve(process.argv[2]);
const lock = JSON.parse(readFileSync(join(root, "package-lock.json"), "utf8"));
const notices = [];
for (const [name, entry] of Object.entries(lock.packages)) {
  if (!name || entry.dev) continue;
  const dir = resolve(root, name);
  if (!dir.startsWith(`${root}${sep}node_modules${sep}`)) throw new Error(`Unexpected package path: ${name}`);
  if (!existsSync(dir)) {
    if (entry.optional) continue;
    throw new Error(`Missing Grafly runtime package: ${name}`);
  }
  const pkg = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
  if (!entry.license || pkg.version !== entry.version || pkg.license !== entry.license) {
    throw new Error(`Grafly package metadata mismatch: ${name}`);
  }
  let licenses = readdirSync(dir).filter((file) => /^licen[sc]e(?:$|[._-])/i.test(file) && readFileSync(join(dir, file), "utf8").trim().length > 0);
  if (!licenses.length && name === "node_modules/standardwebhooks" && entry.version === "1.1.1") {
    const upstreamPath = join(root, "STANDARD-WEBHOOKS-UPSTREAM-LICENSE.txt");
    if (!existsSync(upstreamPath)) throw new Error("Missing standardwebhooks upstream license");
    const upstreamText = readFileSync(upstreamPath, "utf8");
    if (!/\bMIT License\b/i.test(upstreamText) || !/Permission is hereby granted, free of charge/.test(upstreamText) || !/Copyright \(c\) 2023 Svix\b/.test(upstreamText)) {
      throw new Error("standardwebhooks upstream license is not the expected Svix MIT license");
    }
    licenses = ["../../STANDARD-WEBHOOKS-UPSTREAM-LICENSE.txt (upstream)"];
  }
  if (!licenses.length) throw new Error(`Missing Grafly package license: ${name}`);
  notices.push(`${name}@${entry.version} (${entry.license}): ${licenses.join(", ")}`);
}
writeFileSync(join(root, "NPM-LICENSES.txt"), `${notices.join("\n")}\n`);
console.log(`Verified ${notices.length} bundled Grafly runtime package licenses`);
