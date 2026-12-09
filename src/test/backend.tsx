import { mockIPC } from "@tauri-apps/api/mocks";
import { render } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import App from "../App";
import type { AppError, Meeting } from "../api";

type Handler = (args: Record<string, unknown>) => unknown;

export interface Call {
  cmd: string;
  args: Record<string, unknown>;
}

/** Installs a fake backend. Unlisted commands fail loudly; `get_storage_error` defaults to healthy. */
export function mockBackend(handlers: Record<string, Handler>): Call[] {
  const calls: Call[] = [];
  const all: Record<string, Handler> = { get_storage_error: () => null, ...handlers };
  mockIPC((cmd, args) => {
    calls.push({ cmd, args: (args ?? {}) as Record<string, unknown> });
    const handler = all[cmd];
    if (!handler) throw new Error(`unexpected command: ${cmd}`);
    return handler((args ?? {}) as Record<string, unknown>);
  });
  return calls;
}

export function appError(kind: AppError["kind"], message: string): Promise<never> {
  return Promise.reject({ kind, message } satisfies AppError);
}

export function renderApp(path = "/") {
  return render(
    <MemoryRouter initialEntries={[path]}>
      <App />
    </MemoryRouter>,
  );
}

export const callsTo = (calls: Call[], cmd: string) => calls.filter((c) => c.cmd === cmd);

export function sleep(ms: number): Promise<void> {
  const { promise, resolve } = Promise.withResolvers<void>();
  setTimeout(resolve, ms);
  return promise;
}

/** A promise settled later by the test, to hold a backend call in flight. */
export function deferred<T>() {
  return Promise.withResolvers<T>();
}

/** A running meeting with Junior ($60/h) and Senior ($120/h), nobody present yet. */
export function meeting(over: Partial<Meeting> = {}): Meeting {
  return {
    id: "m1",
    name: "Weekly sync",
    notes: "",
    status: "running",
    startedAtMs: 0,
    endedAtMs: null,
    elapsedMs: 0,
    costCents: 0,
    burnCentsPerHour: 0,
    grades: [
      { gradeId: "g1", name: "Junior", centsPerHour: 6000, headcount: 0 },
      { gradeId: "g2", name: "Senior", centsPerHour: 12000, headcount: 0 },
    ],
    timeline: [{ atMs: 0, kind: "started" }],
    ...over,
  };
}
