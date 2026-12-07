import { useMemo, useState } from "react";
import { getAlbums, getArtists, getCharts, type AlbumSummary, type Folder, type LibraryStats } from "../lib/api";
import { useNav } from "../lib/nav";
import { splitGenres, useSettings } from "../lib/settings";
import { useLoad } from "../lib/useLoad";
import AlbumCard from "../components/AlbumCard";
import ArtistCard from "../components/ArtistCard";
import CoverArt from "../components/CoverArt";
import { genreCounts } from "./Library";

/** Horizontal scrolling shelf, Apple Music style. */
function Shelf({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="mt-8">
      <h3 className="mb-3 text-xl font-bold">{title}</h3>
      <div className="-mx-2 flex gap-4 overflow-x-auto px-2 pb-2 [&>*]:w-40 [&>*]:shrink-0">{children}</div>
    </section>
  );
}

function shuffled<T>(xs: T[]): T[] {
  const a = [...xs];
  for (let i = a.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [a[i], a[j]] = [a[j], a[i]];
  }
  return a;
}

function formatScanned(secs: number | null): string {
  return secs ? `Last scanned ${new Date(secs * 1000).toLocaleString()}` : "Never scanned";
}

function FolderRow({
  folder,
  busy,
  onRescan,
  onRemove,
}: {
  folder: Folder;
  busy: boolean;
  onRescan: (id: number) => void;
  onRemove: (id: number) => void;
}) {
  // Removing deletes songs from the library, so require a second click.
  const [confirming, setConfirming] = useState(false);
  const btn = "rounded-full px-3 py-1 text-xs font-semibold transition disabled:opacity-50";

  return (
    <li className="flex items-center gap-4 rounded-md px-3 py-2 hover:bg-white/5">
      <div className="min-w-0 flex-1">
        <div className="truncate text-sm font-medium text-white" title={folder.path}>
          {folder.path}
        </div>
        <div className="text-xs text-neutral-400">
          {folder.trackCount} song{folder.trackCount === 1 ? "" : "s"} · {formatScanned(folder.lastScannedAt)}
        </div>
      </div>
      {confirming ? (
        <div className="flex items-center gap-2">
          <span className="text-xs text-neutral-300">Remove its songs from CallaTune?</span>
          <button
            onClick={() => onRemove(folder.id)}
            className={`${btn} bg-red-500 text-white hover:bg-red-400`}
          >
            Remove
          </button>
          <button onClick={() => setConfirming(false)} className={`${btn} text-neutral-300 hover:text-white`}>
            Cancel
          </button>
        </div>
      ) : (
        <div className="flex items-center gap-2">
          <button
            onClick={() => onRescan(folder.id)}
            disabled={busy}
            className={`${btn} border border-neutral-600 text-white hover:border-white`}
          >
            Rescan
          </button>
          <button
            onClick={() => setConfirming(true)}
            disabled={busy}
            className={`${btn} text-neutral-400 hover:text-red-400`}
          >
            Remove
          </button>
        </div>
      )}
    </li>
  );
}

export default function Home({
  stats,
  folders,
  scanning,
  message,
  onScan,
  onRescan,
  onRemove,
}: {
  stats: LibraryStats | null;
  folders: Folder[];
  scanning: boolean;
  message: string | null;
  onScan: () => void;
  onRescan: (id: number) => void;
  onRemove: (id: number) => void;
}) {
  const empty = !stats || stats.tracks === 0;
  const { navigate } = useNav();
  const trackCount = stats?.tracks ?? 0;
  const { settings } = useSettings();
  const { data: albums } = useLoad(getAlbums, [trackCount]);
  const { data: artists } = useLoad(getArtists, [trackCount]);
  const { data: charts } = useLoad(() => getCharts("all", 12), [trackCount]);

  const genres = useMemo(() => genreCounts(albums ?? [], settings), [albums, settings]);
  const newest = useMemo(
    () => [...(albums ?? [])].sort((a, b) => (b.year ?? 0) - (a.year ?? 0)).slice(0, 15),
    [albums],
  );
  const picks = useMemo(() => shuffled(albums ?? []).slice(0, 15), [albums]);
  const covers = useMemo(() => {
    const m = new Map<string, AlbumSummary>();
    for (const a of albums ?? [])
      if (a.artPath) for (const g of splitGenres(a.genre, settings)) if (!m.has(g)) m.set(g, a);
    return m;
  }, [albums, settings]);
  const goGenre = (genre?: string) => navigate({ name: "library", tab: "albums", genre });
  const topAlbums = charts?.albums ?? [];

  return (
    <div className="px-6 pb-10 pt-2">
      <h2 className="mb-4 text-3xl font-extrabold">Home</h2>

      {genres.length > 0 && (
        <div className="flex gap-2 overflow-x-auto pb-1" role="tablist" aria-label="Genres">
          <button
            role="tab"
            aria-selected
            className="shrink-0 rounded-full bg-white px-4 py-1.5 text-sm font-semibold text-black"
          >
            All
          </button>
          {genres.map(([g]) => (
            <button
              key={g}
              role="tab"
              aria-selected={false}
              onClick={() => goGenre(g)}
              className="shrink-0 rounded-full bg-white/10 px-4 py-1.5 text-sm font-semibold text-white transition-colors hover:bg-white/20"
            >
              {g}
            </button>
          ))}
        </div>
      )}

      {empty ? (
        <p className="mt-8 text-neutral-400">Your library is empty. Add a music folder below to get started.</p>
      ) : (
        <>
          {genres.length === 0 && (
            <p className="mt-4 text-sm text-neutral-400">
              No genre tags found yet. Rescan your folders to read genres from your files.
            </p>
          )}

          {picks.length > 0 && (
            <section className="mt-6 grid gap-4 md:grid-cols-3">
              {picks.slice(0, 3).map((a) => (
                <button
                  key={`${a.album}|${a.artist}`}
                  onClick={() => navigate({ name: "album", album: a.album, artist: a.artist })}
                  className="group flex items-center gap-4 overflow-hidden rounded-xl bg-gradient-to-br from-emerald-900/50 to-neutral-900 p-4 text-left transition-colors hover:from-emerald-800/60"
                >
                  <CoverArt path={a.artPath} className="size-24 shrink-0" />
                  <div className="min-w-0">
                    <div className="text-xs font-bold uppercase tracking-wide text-emerald-400">Featured</div>
                    <div className="truncate text-lg font-bold">{a.album}</div>
                    <div className="truncate text-sm text-neutral-400">{a.artist}</div>
                  </div>
                </button>
              ))}
            </section>
          )}

          {genres.length > 0 && (
            <Shelf title="Browse by Genre">
              {genres.map(([g, n]) => (
                <button
                  key={g}
                  onClick={() => goGenre(g)}
                  className="group relative aspect-square overflow-hidden rounded-lg bg-neutral-800 text-left"
                >
                  <CoverArt
                    path={covers.get(g)?.artPath ?? null}
                    className="absolute inset-0 size-full opacity-60 transition-transform group-hover:scale-105"
                  />
                  <div className="absolute inset-0 bg-gradient-to-t from-black/80 to-transparent" />
                  <div className="absolute bottom-0 p-3">
                    <div className="text-base font-extrabold leading-tight">{g}</div>
                    <div className="text-xs text-neutral-300">
                      {n} album{n === 1 ? "" : "s"}
                    </div>
                  </div>
                </button>
              ))}
            </Shelf>
          )}

          {topAlbums.length > 0 && (
            <Shelf title="Most Played Albums">
              {topAlbums.map((c, i) => (
                <AlbumCard key={`${c.album.album}|${c.album.artist}`} album={c.album} detail={`#${i + 1} • ${c.plays} plays`} />
              ))}
            </Shelf>
          )}

          {newest.length > 0 && (
            <Shelf title="New & Notable">
              {newest.map((a) => <AlbumCard key={`${a.album}|${a.artist}`} album={a} />)}
            </Shelf>
          )}

          {picks.length > 3 && (
            <Shelf title="Albums You Might Like">
              {picks.slice(3).map((a) => <AlbumCard key={`${a.album}|${a.artist}`} album={a} />)}
            </Shelf>
          )}

          {(artists?.length ?? 0) > 0 && (
            <Shelf title="Artists">
              {artists!.slice(0, 15).map((a) => <ArtistCard key={a.name} artist={a} />)}
            </Shelf>
          )}
        </>
      )}

      <section className="mt-12 max-w-2xl border-t border-white/10 pt-6">
        <h3 className="mb-1 text-lg font-bold">{empty ? "Add your music" : "Manage your music"}</h3>
        <p className="mb-4 text-sm text-neutral-300">
          {empty
            ? "Choose a folder and CallaTune will scan it for songs."
            : "Rescan a folder to pick up new or changed files."}
        </p>
        <button
          onClick={onScan}
          disabled={scanning}
          className="rounded-full bg-emerald-500 px-6 py-2 text-sm font-bold text-black transition hover:scale-105 hover:bg-emerald-400 disabled:opacity-50 disabled:hover:scale-100"
        >
          {scanning ? "Scanning…" : "Choose folder"}
        </button>
        {message && <p className="mt-3 text-sm text-neutral-300">{message}</p>}

        <h4 className="mb-2 mt-6 text-sm font-bold uppercase tracking-wide text-neutral-400">Your folders</h4>
        {folders.length === 0 ? (
          <p className="text-sm text-neutral-400">
            No folders yet. Folders you add appear here so you can rescan or remove them.
          </p>
        ) : (
          <ul className="flex flex-col">
            {folders.map((f) => (
              <FolderRow key={f.id} folder={f} busy={scanning} onRescan={onRescan} onRemove={onRemove} />
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
