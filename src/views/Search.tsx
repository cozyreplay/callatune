import { useDisplayTitle } from "../lib/settings";
import { searchLibrary, type AlbumSummary, type ArtistSummary, type Playlist, type SearchResults, type Track } from "../lib/api";
import { useNav } from "../lib/nav";
import { usePlayback } from "../lib/playback";
import { useLoad } from "../lib/useLoad";
import AlbumCard, { CARD_GRID } from "../components/AlbumCard";
import ArtistCard from "../components/ArtistCard";
import CoverArt from "../components/CoverArt";
import PlaylistCard, { PlaylistCover } from "../components/PlaylistCard";
import TrackTable from "../components/TrackTable";

type Top =
  | { kind: "artist"; artist: ArtistSummary }
  | { kind: "track"; track: Track }
  | { kind: "album"; album: AlbumSummary }
  | { kind: "playlist"; playlist: Playlist };

/** Best single match: a name that starts with the query wins, then songs, albums, playlists. */
function pickTop(q: string, r: SearchResults): Top | null {
  const lower = q.trim().toLowerCase();
  const artist = r.artists[0];
  if (artist && artist.name.toLowerCase().startsWith(lower)) return { kind: "artist", artist };
  if (r.tracks[0]) return { kind: "track", track: r.tracks[0] };
  if (r.albums[0]) return { kind: "album", album: r.albums[0] };
  if (artist) return { kind: "artist", artist };
  if (r.playlists[0]) return { kind: "playlist", playlist: r.playlists[0] };
  return null;
}

export default function Search({ q }: { q: string }) {
  const query = q.trim();
  const { data, loading, error } = useLoad(
    () => (query ? searchLibrary(query, 50) : Promise.resolve(null)),
    [query],
  );

  if (!query) {
    return (
      <div className="flex h-full min-h-64 flex-col items-center justify-center gap-2 p-6 text-center">
        <h2 className="text-2xl font-bold">Search your library</h2>
        <p className="text-neutral-400">Find songs, artists, albums and playlists. Press Ctrl+K to jump to search.</p>
      </div>
    );
  }
  if (error) {
    return <p className="p-6 text-red-400">Search failed: {error}</p>;
  }
  if (!data) return loading ? null : null;

  const total = data.tracks.length + data.artists.length + data.albums.length + data.playlists.length;
  if (total === 0) {
    return (
      <div className="flex h-full min-h-64 flex-col items-center justify-center gap-2 p-6 text-center">
        <h2 className="text-2xl font-bold">No results for “{query}”</h2>
        <p className="text-neutral-400">Check the spelling, or try a shorter search.</p>
      </div>
    );
  }

  const top = pickTop(query, data);

  return (
    <div className="flex flex-col gap-8 px-6 pb-8 pt-2">
      {top && (
        <section>
          <h3 className="mb-3 text-2xl font-bold">Top result</h3>
          <TopResult top={top} />
        </section>
      )}
      {data.tracks.length > 0 && (
        <section>
          <h3 className="mb-2 text-2xl font-bold">Songs</h3>
          <TrackTable tracks={data.tracks} />
        </section>
      )}
      {data.artists.length > 0 && (
        <section>
          <h3 className="mb-3 text-2xl font-bold">Artists</h3>
          <div className={CARD_GRID}>
            {data.artists.map((a) => (
              <ArtistCard key={a.name} artist={a} />
            ))}
          </div>
        </section>
      )}
      {data.albums.length > 0 && (
        <section>
          <h3 className="mb-3 text-2xl font-bold">Albums</h3>
          <div className={CARD_GRID}>
            {data.albums.map((a) => (
              <AlbumCard key={`${a.album}|${a.artist}`} album={a} />
            ))}
          </div>
        </section>
      )}
      {data.playlists.length > 0 && (
        <section>
          <h3 className="mb-3 text-2xl font-bold">Playlists</h3>
          <div className={CARD_GRID}>
            {data.playlists.map((p) => (
              <PlaylistCard key={p.id} playlist={p} />
            ))}
          </div>
        </section>
      )}
    </div>
  );
}

function TopResult({ top }: { top: Top }) {
  const { navigate } = useNav();
  const pb = usePlayback();
  const displayTitle = useDisplayTitle();

  let cover: React.ReactNode;
  let title: string;
  let subtitle: string;
  let open: () => void;
  switch (top.kind) {
    case "artist":
      cover = <CoverArt path={top.artist.artPath} className="h-24 w-24 !rounded-full" />;
      title = top.artist.name;
      subtitle = "Artist";
      open = () => navigate({ name: "artist", artist: top.artist.name });
      break;
    case "track":
      cover = <CoverArt path={top.track.artPath} className="h-24 w-24" />;
      title = displayTitle(top.track.title);
      subtitle = `Song • ${top.track.artists.join(", ")}`;
      // Playing here would surprise; open the song page and let the user choose.
      open = () => navigate({ name: "song", id: top.track.id });
      break;
    case "album":
      cover = <CoverArt path={top.album.artPath} className="h-24 w-24" />;
      title = top.album.album;
      subtitle = `Album • ${top.album.artist}`;
      open = () => navigate({ name: "album", album: top.album.album, artist: top.album.artist });
      break;
    case "playlist":
      cover = <PlaylistCover artPaths={top.playlist.artPaths} className="h-24 w-24" />;
      title = top.playlist.name;
      subtitle = "Playlist";
      open = () => navigate({ name: "playlist", id: top.playlist.id });
      break;
  }

  return (
    <div className="flex w-full max-w-md items-center gap-4 rounded-lg bg-neutral-900/60 p-4 transition-colors hover:bg-neutral-800">
      <button onClick={open} className="flex min-w-0 flex-1 items-center gap-4 text-left">
        {cover}
        <div className="min-w-0">
          <div className="truncate text-2xl font-extrabold">{title}</div>
          <div className="truncate text-sm text-neutral-400">{subtitle}</div>
        </div>
      </button>
      {top.kind === "track" && (
        <button
          onClick={() => pb.playContext([top.track], 0)}
          aria-label={`Play ${top.track.title}`}
          className="flex h-12 w-12 shrink-0 items-center justify-center rounded-full bg-green-500 text-black hover:scale-105"
        >
          <svg viewBox="0 0 24 24" className="h-6 w-6 fill-current">
            <path d="M8 5v14l11-7z" />
          </svg>
        </button>
      )}
    </div>
  );
}
