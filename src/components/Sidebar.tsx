import { useEffect, useRef, useState } from "react";
import { THEMES, useSettings } from "../lib/settings";
import { sectionOf, useNav, type Route, type Section } from "../lib/nav";
import { usePlaylists } from "../lib/playlists";

const items: { id: Section; route: Route; label: string; icon: string }[] = [
  { id: "home", route: { name: "home" }, label: "Home", icon: "M3 11l9-8 9 8v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z" },
  {
    id: "search",
    route: { name: "search", q: "" },
    label: "Search",
    icon: "M15.5 14h-.79l-.28-.27A6.47 6.47 0 0 0 16 9.5 6.5 6.5 0 1 0 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z",
  },
  { id: "library", route: { name: "library" }, label: "Your Library", icon: "M4 4h3v16H4zM9 4h3v16H9zM14.5 5.2l2.9-.8 4 15.4-2.9.8z" },
  { id: "charts", route: { name: "charts" }, label: "Your Charts", icon: "M4 20V10h4v10zM10 20V4h4v16zM16 20v-7h4v7z" },
  { id: "stats", route: { name: "stats" }, label: "Listening Stats", icon: "M11 2a10 10 0 1 0 11 11H11zM13 2v9h9a9 9 0 0 0-9-9z" },
];

/** The CallaTune logo/title; clicking it drops down the theme choices. */
function BrandMenu() {
  const { settings, update } = useSettings();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <div ref={ref} className="relative">
      <button
        onClick={() => setOpen((o) => !o)}
        aria-haspopup="menu"
        aria-expanded={open}
        className="flex w-full items-center gap-2 px-3 py-4 text-left"
      >
        <div className="flex h-8 w-8 items-center justify-center rounded-full bg-emerald-500 text-black">
          <svg viewBox="0 0 24 24" className="h-4 w-4 fill-current">
            <path d="M9 3v12.3A3.5 3.5 0 1 0 11 18.5V7h7V3z" />
          </svg>
        </div>
        <span className="text-xl font-extrabold tracking-tight">CallaTune</span>
        <svg viewBox="0 0 24 24" className={`h-4 w-4 fill-neutral-400 transition-transform ${open ? "rotate-180" : ""}`}>
          <path d="M7 10l5 5 5-5z" />
        </svg>
      </button>
      {open && (
        <div role="menu" className="theme-menu absolute left-3 top-full z-50 w-56 rounded-md bg-neutral-800 p-1 shadow-xl ring-1 ring-white/10">
          <div className="px-3 py-2 text-xs font-bold uppercase tracking-wide text-neutral-400">Themes:</div>
          {THEMES.map((t) => {
            const current = settings.theme === t.id;
            return (
              <button
                key={t.id}
                role="menuitemradio"
                aria-checked={current}
                onClick={() => {
                  void update("theme", t.id);
                  setOpen(false);
                }}
                className={`block w-full rounded px-3 py-2 text-left text-sm hover:bg-white/10 ${current ? "font-bold text-white" : "text-neutral-300"}`}
              >
                {t.name}
                {current && <span className="font-normal text-neutral-400"> (Current theme)</span>}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}

export default function Sidebar() {
  const { route, navigate } = useNav();
  const pl = usePlaylists();
  const section = sectionOf(route);

  const createPlaylist = async () => {
    try {
      const p = await pl.create(`New playlist ${pl.playlists.length + 1}`);
      navigate({ name: "playlist", id: p.id });
    } catch (e) {
      pl.notify(`Couldn't create playlist: ${e}`);
    }
  };

  return (
    <nav className="flex w-64 shrink-0 flex-col gap-2 bg-black p-3">
      <BrandMenu />
      <div className="rounded-lg bg-neutral-900 p-2">
        {items.map((it) => {
          const active = it.id === section;
          return (
            <button
              key={it.id}
              onClick={() => {
                // Keep the current query if we're already searching.
                if (it.id === "search" && route.name === "search") return;
                navigate(it.route);
              }}
              aria-current={active ? "page" : undefined}
              className={`flex w-full items-center gap-4 rounded-md px-3 py-3 text-left text-sm font-bold transition-colors ${
                active ? "text-white" : "text-neutral-400 hover:text-white"
              }`}
            >
              <svg viewBox="0 0 24 24" className="h-6 w-6 fill-current">
                <path d={it.icon} />
              </svg>
              {it.label}
            </button>
          );
        })}
      </div>

      <div className="flex min-h-0 flex-1 flex-col rounded-lg bg-neutral-900 p-2">
        <div className="flex items-center justify-between px-3 py-2">
          <button
            onClick={() => navigate({ name: "playlists" })}
            className={`text-sm font-bold transition-colors ${
              section === "playlists" && route.name === "playlists" ? "text-white" : "text-neutral-400 hover:text-white"
            }`}
          >
            Playlists
          </button>
          <button
            onClick={() => void createPlaylist()}
            aria-label="Create playlist"
            title="Create playlist"
            className="flex h-7 w-7 items-center justify-center rounded-full text-lg text-neutral-400 transition-colors hover:bg-white/10 hover:text-white"
          >
            +
          </button>
        </div>
        <div className="min-h-0 flex-1 overflow-y-auto">
          {pl.playlists.length === 0 ? (
            <p className="px-3 py-2 text-xs text-neutral-500">No playlists yet.</p>
          ) : (
            pl.playlists.map((p) => {
              const active = route.name === "playlist" && route.id === p.id;
              return (
                <button
                  key={p.id}
                  onClick={() => navigate({ name: "playlist", id: p.id })}
                  className={`block w-full truncate rounded-md px-3 py-2 text-left text-sm transition-colors hover:bg-white/10 ${
                    active ? "bg-white/10 text-white" : "text-neutral-300"
                  }`}
                >
                  {p.name}
                </button>
              );
            })
          )}
        </div>
      </div>

      <button
        onClick={() => navigate({ name: "settings" })}
        aria-current={section === "settings" ? "page" : undefined}
        className={`flex items-center gap-4 rounded-lg bg-neutral-900 px-5 py-3 text-left text-sm font-bold transition-colors ${
          section === "settings" ? "text-white" : "text-neutral-400 hover:text-white"
        }`}
      >
        <svg viewBox="0 0 24 24" className="h-6 w-6 fill-current">
          <path d="M19.14 12.94c.04-.31.06-.63.06-.94s-.02-.63-.06-.94l2.03-1.58a.5.5 0 0 0 .12-.64l-1.92-3.32a.5.5 0 0 0-.61-.22l-2.39.96a7.03 7.03 0 0 0-1.62-.94l-.36-2.54a.5.5 0 0 0-.5-.42h-3.84a.5.5 0 0 0-.5.42l-.36 2.54c-.59.24-1.13.56-1.62.94l-2.39-.96a.5.5 0 0 0-.61.22L2.71 8.84a.5.5 0 0 0 .12.64l2.03 1.58c-.04.31-.06.63-.06.94s.02.63.06.94l-2.03 1.58a.5.5 0 0 0-.12.64l1.92 3.32c.13.22.39.31.61.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.26.42.5.42h3.84c.25 0 .46-.18.5-.42l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.09.48 0 .61-.22l1.92-3.32a.5.5 0 0 0-.12-.64l-2.03-1.58zM12 15.6A3.6 3.6 0 1 1 12 8.4a3.6 3.6 0 0 1 0 7.2z" />
        </svg>
        Settings
      </button>
    </nav>
  );
}
