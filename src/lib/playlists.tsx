import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  addToPlaylist,
  createPlaylist,
  deletePlaylist,
  getPlaylists,
  renamePlaylist,
  type Playlist,
} from "./api";

interface PlaylistsApi {
  playlists: Playlist[];
  /** Bumps on every change so open views can refetch what they show. */
  revision: number;
  refresh: () => Promise<void>;
  create: (name?: string) => Promise<Playlist>;
  rename: (id: number, name: string) => Promise<void>;
  remove: (id: number) => Promise<void>;
  /** Adds tracks and shows a toast; resolves to how many were added. */
  addTracks: (id: number, trackIds: number[]) => Promise<number>;
  /** Short status message shown bottom-center. */
  notify: (message: string) => void;
  /** Call after a view mutates a playlist itself (reorder / remove entry). */
  touch: () => Promise<void>;
}

const Ctx = createContext<PlaylistsApi | null>(null);

export function PlaylistsProvider({ children }: { children: ReactNode }) {
  const [playlists, setPlaylists] = useState<Playlist[]>([]);
  const [revision, setRevision] = useState(0);
  const [toast, setToast] = useState<string | null>(null);
  const timer = useRef<number | undefined>(undefined);

  const notify = useCallback((message: string) => {
    setToast(message);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setToast(null), 2500);
  }, []);

  const refresh = useCallback(async () => {
    setPlaylists(await getPlaylists());
    setRevision((r) => r + 1);
  }, []);

  useEffect(() => {
    refresh().catch((e) => notify(`Failed to load playlists: ${e}`));
    return () => window.clearTimeout(timer.current);
  }, [refresh, notify]);

  const create = useCallback(
    async (name?: string) => {
      const p = await createPlaylist(name ?? "New playlist");
      await refresh();
      return p;
    },
    [refresh],
  );

  const rename = useCallback(
    async (id: number, name: string) => {
      await renamePlaylist(id, name);
      await refresh();
    },
    [refresh],
  );

  const remove = useCallback(
    async (id: number) => {
      await deletePlaylist(id);
      await refresh();
    },
    [refresh],
  );

  const addTracks = useCallback(
    async (id: number, trackIds: number[]) => {
      try {
        const added = await addToPlaylist(id, trackIds);
        await refresh();
        notify(`Added ${added} song${added === 1 ? "" : "s"} to playlist`);
        return added;
      } catch (e) {
        notify(`Couldn't add to playlist: ${e}`);
        return 0;
      }
    },
    [refresh, notify],
  );

  const api = useMemo<PlaylistsApi>(
    () => ({ playlists, revision, refresh, create, rename, remove, addTracks, notify, touch: refresh }),
    [playlists, revision, refresh, create, rename, remove, addTracks, notify],
  );

  return (
    <Ctx.Provider value={api}>
      {children}
      {toast && (
        <div
          role="status"
          className="pointer-events-none fixed bottom-28 left-1/2 z-50 -translate-x-1/2 rounded-md bg-white px-4 py-2 text-sm font-semibold text-black shadow-lg"
        >
          {toast}
        </div>
      )}
    </Ctx.Provider>
  );
}

export function usePlaylists(): PlaylistsApi {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("usePlaylists must be used inside PlaylistsProvider");
  return ctx;
}
