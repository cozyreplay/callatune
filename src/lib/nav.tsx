import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";

export type Route =
  | { name: "home" }
  | { name: "library"; tab?: "songs" | "albums" | "artists"; genre?: string }
  | { name: "charts" }
  | { name: "stats" }
  | { name: "search"; q: string }
  | { name: "playlists" }
  | { name: "playlist"; id: number }
  | { name: "artist"; artist: string }
  | { name: "album"; album: string; artist: string }
  | { name: "song"; id: number }
  | { name: "lyrics" }
  | { name: "settings" };

/** Which sidebar entry a route belongs under. */
export type Section = "home" | "library" | "charts" | "stats" | "search" | "playlists" | "lyrics" | "settings";

export function sectionOf(r: Route): Section {
  switch (r.name) {
    case "artist":
    case "album":
    case "song":
      return "library";
    case "playlist":
      return "playlists";
    default:
      return r.name;
  }
}

interface NavState {
  stack: Route[];
  index: number;
}

interface NavApi {
  route: Route;
  navigate: (route: Route, opts?: { replace?: boolean }) => void;
  back: () => void;
  forward: () => void;
  canBack: boolean;
  canForward: boolean;
}

const NavContext = createContext<NavApi | null>(null);

const same = (a: Route, b: Route) => JSON.stringify(a) === JSON.stringify(b);

export function NavProvider({ children }: { children: ReactNode }) {
  const [state, setState] = useState<NavState>({ stack: [{ name: "home" }], index: 0 });

  const navigate = useCallback((route: Route, opts?: { replace?: boolean }) => {
    setState((s) => {
      if (same(s.stack[s.index], route)) return s;
      const base = s.stack.slice(0, opts?.replace ? s.index : s.index + 1);
      return { stack: [...base, route], index: base.length };
    });
  }, []);

  const back = useCallback(() => setState((s) => (s.index > 0 ? { ...s, index: s.index - 1 } : s)), []);
  const forward = useCallback(
    () => setState((s) => (s.index < s.stack.length - 1 ? { ...s, index: s.index + 1 } : s)),
    [],
  );

  // Alt+Left/Right and the mouse back/forward buttons.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!e.altKey) return;
      if (e.key === "ArrowLeft") back();
      else if (e.key === "ArrowRight") forward();
    };
    const onMouse = (e: MouseEvent) => {
      if (e.button === 3) back();
      else if (e.button === 4) forward();
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("mouseup", onMouse);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("mouseup", onMouse);
    };
  }, [back, forward]);

  const api = useMemo<NavApi>(
    () => ({
      route: state.stack[state.index],
      navigate,
      back,
      forward,
      canBack: state.index > 0,
      canForward: state.index < state.stack.length - 1,
    }),
    [state, navigate, back, forward],
  );

  return <NavContext.Provider value={api}>{children}</NavContext.Provider>;
}

export function useNav(): NavApi {
  const ctx = useContext(NavContext);
  if (!ctx) throw new Error("useNav must be used inside NavProvider");
  return ctx;
}
