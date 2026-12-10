import assert from "node:assert/strict";
import { test } from "node:test";
import { demoBackend } from "../app/src/platform/backend/demo.ts";
import { devBackend } from "../app/src/platform/backend/dev.ts";

test("development agent status preserves detected variable names", async () => {
  const original = globalThis.fetch;
  const calls: string[] = [];
  globalThis.fetch = async (input) => {
    calls.push(String(input));
    return new Response(JSON.stringify([{ id: "claude", apiKeyEnv: ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"] }]));
  };
  try {
    const [agent] = await devBackend.agents();
    assert.deepEqual(agent.apiKeyEnv, ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"]);
    assert.deepEqual(calls, ["/api/agents"]);
  } finally { globalThis.fetch = original; }
});

test("demo agent statuses contain no detected API variables", async () => {
  for (const agent of await demoBackend.agents()) assert.deepEqual(agent.apiKeyEnv, []);
});

test("development API billing mode reads and saves through /api/billing", async () => {
  const original = globalThis.fetch;
  const calls: string[] = [];
  globalThis.fetch = async (input, init) => {
    calls.push(`${init?.method ?? "GET"} ${String(input)}`);
    return new Response(JSON.stringify({ mode: "subscription" }));
  };
  try {
    assert.deepEqual(await devBackend.billing(), { mode: "subscription" });
    assert.deepEqual(await devBackend.setBilling("subscription"), { mode: "subscription" });
    assert.deepEqual(calls, ["GET /api/billing", "POST /api/billing?mode=subscription"]);
  } finally { globalThis.fetch = original; }
});

test("demo API billing mode starts at warn and keeps the saved mode", async () => {
  assert.deepEqual(await demoBackend.billing(), { mode: "warn" });
  assert.deepEqual(await demoBackend.setBilling("subscription"), { mode: "subscription" });
  assert.deepEqual(await demoBackend.billing(), { mode: "subscription" });
  await demoBackend.setBilling("warn");
});

test("sign-in asks for the person's own setup with no profile, and there is no setup action (ADR-0052)", async () => {
  const original = globalThis.fetch;
  const calls: string[] = [];
  globalThis.fetch = async (input, init) => {
    calls.push(`${init?.method ?? "GET"} ${String(input)}`);
    return new Response(JSON.stringify({ ok: true, message: "열림" }));
  };
  try {
    assert.deepEqual(await devBackend.login("codex"), { ok: true, message: "열림" });
    assert.deepEqual(calls, ["POST /api/agents/codex/login"]);
  } finally { globalThis.fetch = original; }
  assert.equal("setup" in devBackend, false);
  assert.equal("setup" in demoBackend, false);
});
