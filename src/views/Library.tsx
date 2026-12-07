import { useMemo } from "react";
import { getAlbums, getArtists, type AlbumSummary, type Track } from "../lib/api";
import { useNav } from "../lib/nav";
import { splitGenres, useSettings, type AppSettings } from "../lib/settings";
import { useLoad } from "../lib/useLoad";
import AlbumCard, { CARD_GRID } from "../components/AlbumCard";
import ArtistCard from "../components/ArtistCard";
import TrackTable from "../components/TrackTable";

type Tab = "songs" | "albums" | "artists";
const TABS: { id: Tab; label: string }[] = [
  { id: "songs", label: "Songs" },
  { id: "albums", label: "Albums" },
  { id: "artists", label: "Artists" },
];

export default function Library({ tracks, tab = "songs", genre }: { tracks: Track[]; tab?: Tab; genre?: string }) {
  const { navigate } = useNav();

  if (tracks.length === 0) {
    return (
      <div className="flex h-full min-h-64 flex-col items-center justify-center gap-2 text-center">
        <h2 className="text-2xl font-bold">Your library is empty</h2>
        <p className="text-neutral-400">Go to Home and choose a music folder to scan.</p>
      </div>
    );
  }

  return (
    <div className="px-6 pb-8 pt-2">
      <h2 className="mb-4 text-3xl font-extrabold">Your Library</h2>
      <div className="mb-4 flex gap-2" role="tablist">
        {TABS.map((t) => (
          <button
            key={t.id}
            role="tab"
            aria-selected={tab === t.id}
            // Replace so Back from an album returns to this same tab without piling up history.
            onClick={() => navigate({ name: "library", tab: t.id }, { replace: true })}
            className={`rounded-full px-4 py-1.5 text-sm font-semibold transition-colors ${
              tab === t.id ? "bg-white text-black" : "bg-white/10 text-white hover:bg-white/20"
            }`}
          >
            {t.label}
          </button>
        ))}
      </div>
      {tab === "songs" && <TrackTable tracks={tracks} />}
      {tab === "albums" && <AlbumsGrid tracks={tracks} genre={genre} />}
      {tab === "artists" && <ArtistsGrid tracks={tracks} />}
    </div>
  );
}

function AlbumsGrid({ tracks, genre }: { tracks: Track[]; genre?: string }) {
  const { navigate } = useNav();
  // `tracks` changes identity when the library is rescanned, which refreshes this list.
  const { data } = useLoad(getAlbums, [tracks]);
  const { settings } = useSettings();
  const genres = useMemo(() => genreCounts(data ?? [], settings), [data, settings]);
  const shown = genre
    ? data?.filter((a) => splitGenres(a.genre, settings).some((g) => g.toLowerCase() === genre.toLowerCase()))
    : data;
  const pill = (active: boolean) =>
    `shrink-0 rounded-full px-3 py-1 text-xs font-semibold transition-colors ${
      active ? "bg-emerald-500 text-black" : "bg-white/10 text-neutral-200 hover:bg-white/20"
    }`;
  const setGenre = (g?: string) => navigate({ name: "library", tab: "albums", genre: g }, { replace: true });

  return (
    <>
      {genres.length > 0 && (
        <div className="mb-4 flex flex-wrap items-center gap-2" aria-label="Filter by genre">
          <button onClick={() => setGenre(undefined)} className={pill(!genre)}>
            All genres
          </button>
          {genres.map(([g, n]) => (
            <button key={g} onClick={() => setGenre(g)} className={pill(genre === g)}>
              {g} <span className="opacity-60">{n}</span>
            </button>
          ))}
        </div>
      )}
      {genre && shown?.length === 0 && <p className="text-sm text-neutral-400">No albums in this genre.</p>}
      <div className={CARD_GRID}>
        {shown?.map((a) => <AlbumCard key={`${a.album}|${a.artist}`} album={a} />)}
      </div>
    </>
  );
}

/** Genres present in `albums` with their album counts, biggest first. */
export function genreCounts(albums: AlbumSummary[], settings: AppSettings): [string, number][] {
  const m = new Map<string, number>();
  for (const a of albums) for (const g of splitGenres(a.genre, settings)) m.set(g, (m.get(g) ?? 0) + 1);
  return [...m].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}

function ArtistsGrid({ tracks }: { tracks: Track[] }) {
  const { data } = useLoad(getArtists, [tracks]);
  return (
    <div className={CARD_GRID}>
      {data?.map((a) => <ArtistCard key={a.name} artist={a} />)}
    </div>
  );
}
