import { useSyncExternalStore } from "react";

import { errorText } from "../lib/format.ts";
import type { AgentStatus, Backend } from "../platform/backend/index.ts";

/** The agent check, as every screen sees it. */
export interface AgentCheck {
  /** The newest list: this launch's check, else the one the last launch saw (`remembered`). */
  agents?: AgentStatus[];
  /** Why the newest check failed; the list above stays. */
  error?: string;
  checking: boolean;
  /** `agents` comes from an earlier launch and is being checked again. */
  remembered: boolean;
}

interface Storage {
  get: (key: string) => string | null;
  set: (key: string, value: string) => void;
}

/** The key the person's own CLI setup was remembered under before ADR-0052 removed the project_O profile, so its last answer carries over. */
const STORAGE_KEY = "project-o.agents.normal";

/**
 * The agent CLIs' state shared by onboarding, Settings → 에이전트 and the composer: `o agents
 * status` takes 8–10 s, so it runs once until someone asks again ("다시 확인", after an install
 * or sign-in), not once per screen. The last answer is kept in this browser's storage, so the
 * next launch can pick a lead at once while it checks again. Only the newest check may land.
 */
export function createAgentStore(load: () => Promise<AgentStatus[]>, storage?: Storage) {
  let agents: AgentStatus[] | undefined;
  try {
    const saved = storage?.get(STORAGE_KEY);
    const parsed: unknown = saved ? JSON.parse(saved) : undefined;
    if (Array.isArray(parsed)) agents = parsed as AgentStatus[];
  } catch {
    // Nothing usable remembered.
  }
  // Checking from the start: the first screen to look starts the check.
  let state: AgentCheck = { agents, checking: true, remembered: agents !== undefined };
  const listeners = new Set<() => void>();
  let ticket = 0;
  let asked = false;

  const set = (next: AgentCheck) => {
    state = next;
    for (const listener of listeners) listener();
  };

  const check = async () => {
    asked = true;
    const mine = ++ticket;
    set({ ...state, checking: true });
    try {
      const agents = await load();
      if (mine !== ticket) return;
      set({ agents, checking: false, remembered: false });
      try {
        storage?.set(STORAGE_KEY, JSON.stringify(agents));
      } catch {
        // Not remembered: the next launch checks first.
      }
    } catch (error) {
      if (mine === ticket) set({ ...state, checking: false, error: errorText(error) });
    }
  };

  return {
    get: () => state,
    /** Listens to the check, starting it the first time anyone looks. */
    subscribe: (listener: () => void) => {
      listeners.add(listener);
      if (!asked) void check();
      return () => void listeners.delete(listener);
    },
    check,
  };
}

const browserStorage: Storage = {
  get: (key) => {
    try {
      return window.localStorage.getItem(key);
    } catch {
      return null;
    }
  },
  set: (key, value) => {
    try {
      window.localStorage.setItem(key, value);
    } catch {
      // Private window or blocked storage: nothing is remembered.
    }
  },
};

const stores = new WeakMap<Backend, ReturnType<typeof createAgentStore>>();

/** The shared agent check of this backend, and a way to run it again. */
export function useAgentCheck(api: Backend) {
  let store = stores.get(api);
  if (!store) {
    store = createAgentStore(() => api.agents(), browserStorage);
    stores.set(api, store);
  }
  const shared = store;
  const state = useSyncExternalStore(shared.subscribe, shared.get);
  return { ...state, recheck: shared.check };
}
