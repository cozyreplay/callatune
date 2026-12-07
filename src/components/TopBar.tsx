import { useEffect, useRef, useState } from "react";
import { useNav } from "../lib/nav";

const arrow = "flex h-8 w-8 items-center justify-center rounded-full bg-black/60 text-white transition-colors";

/** Sticky bar above every page: history arrows and the global search box. */
export default function TopBar() {
  const { route, navigate, back, forward, canBack, canForward } = useNav();
  const inputRef = useRef<HTMLInputElement>(null);
  const onSearch = route.name === "search";
  const routeQ = onSearch ? route.q : "";
  const [text, setText] = useState(routeQ);

  // Follow the route (e.g. Back to a previous search) without fighting what the user is typing.
  useEffect(() => {
    setText(routeQ);
  }, [routeQ]);

  // Debounced: typing navigates to search (pushing one history entry, then replacing it).
  useEffect(() => {
    if (text === routeQ || (!onSearch && !text.trim())) return;
    const t = window.setTimeout(() => navigate({ name: "search", q: text }, { replace: onSearch }), 200);
    return () => window.clearTimeout(t);
  }, [text, routeQ, onSearch, navigate]);

  // Ctrl/Cmd+K focuses search from anywhere.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        inputRef.current?.focus();
        inputRef.current?.select();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div className="sticky top-0 z-20 flex h-16 items-center gap-3 bg-neutral-900/90 px-6 backdrop-blur">
      <button onClick={back} disabled={!canBack} aria-label="Back" className={`${arrow} disabled:opacity-40 enabled:hover:bg-black`}>
        ‹
      </button>
      <button
        onClick={forward}
        disabled={!canForward}
        aria-label="Forward"
        className={`${arrow} disabled:opacity-40 enabled:hover:bg-black`}
      >
        ›
      </button>
      <div className="relative ml-2 w-full max-w-md">
        <svg viewBox="0 0 24 24" className="pointer-events-none absolute left-3 top-1/2 h-5 w-5 -translate-y-1/2 fill-neutral-400">
          <path d="M15.5 14h-.79l-.28-.27A6.47 6.47 0 0 0 16 9.5 6.5 6.5 0 1 0 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z" />
        </svg>
        <input
          ref={inputRef}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => e.key === "Escape" && e.currentTarget.blur()}
          placeholder="What do you want to play?"
          aria-label="Search"
          className="w-full rounded-full bg-neutral-800 py-2.5 pl-10 pr-4 text-sm text-white placeholder-neutral-500 outline-none ring-1 ring-transparent hover:ring-neutral-600 focus:ring-white"
        />
      </div>
    </div>
  );
}
