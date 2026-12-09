import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorMessage, type Totals } from "./api";

export const TICK_MS = 250;

interface LoadState<T> {
  data: T | null;
  error: string | null;
  loading: boolean;
}

/** Runs `load` on mount and on `reload()`. Errors are kept as a message; data is kept across reloads. */
export function useLoad<T>(load: () => Promise<T>) {
  const [state, setState] = useState<LoadState<T>>({ data: null, error: null, loading: true });
  const loadRef = useRef(load);
  loadRef.current = load;
  const alive = useRef(true);

  const reload = useCallback(async () => {
    try {
      const data = await loadRef.current();
      if (alive.current) setState({ data, error: null, loading: false });
    } catch (e) {
      if (alive.current) setState((s) => ({ ...s, error: errorMessage(e), loading: false }));
    }
  }, []);

  useEffect(() => {
    alive.current = true;
    void reload();
    return () => {
      alive.current = false;
    };
  }, [reload]);

  return { ...state, reload };
}

/**
 * Live numbers for the active meeting. Polls the backend every TICK_MS while `running`,
 * so Rust stays the single source of truth for time and cost. `set` applies the result of
 * a user action immediately and discards any poll response that was already in flight.
 */
export function useLiveTotals(seed: Totals | null, running: boolean) {
  const [totals, setTotalsState] = useState<Totals | null>(seed);
  const [pollError, setPollError] = useState<string | null>(null);
  const epoch = useRef(0);

  const set = useCallback((t: Totals | null) => {
    epoch.current += 1;
    setTotalsState(t);
  }, []);

  useEffect(() => {
    if (!running) return;
    let stopped = false;
    const tick = async () => {
      const startedAt = epoch.current;
      try {
        const t = await api.getActiveTotals();
        if (stopped || startedAt !== epoch.current) return;
        setPollError(null);
        // null means the meeting is gone (finished elsewhere); keep the last numbers.
        if (t) setTotalsState(t);
      } catch (e) {
        if (!stopped) setPollError(errorMessage(e));
      }
    };
    void tick();
    const handle = setInterval(() => void tick(), TICK_MS);
    return () => {
      stopped = true;
      clearInterval(handle);
    };
  }, [running]);

  return { totals, set, pollError };
}

