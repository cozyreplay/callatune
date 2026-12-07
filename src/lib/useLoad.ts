import { useEffect, useState, type DependencyList } from "react";

export interface Loaded<T> {
  data: T | undefined;
  loading: boolean;
  error: string | null;
}

/**
 * Runs an async loader whenever `deps` change. Stale responses are dropped, and the previous
 * data stays visible while a reload is in flight (no flash of empty state).
 */
export function useLoad<T>(loader: () => Promise<T>, deps: DependencyList): Loaded<T> {
  const [state, setState] = useState<Loaded<T>>({ data: undefined, loading: true, error: null });

  useEffect(() => {
    let cancelled = false;
    setState((s) => ({ ...s, loading: true, error: null }));
    loader().then(
      (data) => !cancelled && setState({ data, loading: false, error: null }),
      (e) => !cancelled && setState((s) => ({ ...s, loading: false, error: String(e) })),
    );
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);

  return state;
}
