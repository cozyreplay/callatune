import type { Playlist } from "../lib/api";
import { useNav } from "../lib/nav";
import CoverArt from "./CoverArt";

/** Cover for a playlist: single art, 2x2 mosaic when there are 4+, or a placeholder tile. */
export function PlaylistCover({ artPaths, className = "aspect-square w-full" }: { artPaths: string[]; className?: string }) {
  if (artPaths.length >= 4) {
    return (
      <div className={`${className} grid shrink-0 grid-cols-2 grid-rows-2 overflow-hidden rounded`}>
        {artPaths.slice(0, 4).map((p) => (
          <CoverArt key={p} path={p} className="h-full w-full !rounded-none" />
        ))}
      </div>
    );
  }
  if (artPaths.length > 0) return <CoverArt path={artPaths[0]} className={className} />;
  return (
    <div className={`${className} flex shrink-0 items-center justify-center rounded bg-neutral-800 text-neutral-500`}>
      <svg viewBox="0 0 24 24" className="h-1/3 w-1/3 fill-current">
        <path d="M15 6H3v2h12V6zm0 4H3v2h12v-2zM3 16h8v-2H3v2zM17 6v8.18A3 3 0 1 0 19 17V8h3V6h-5z" />
      </svg>
    </div>
  );
}

export default function PlaylistCard({ playlist }: { playlist: Playlist }) {
  const { navigate } = useNav();
  return (
    <button
      data-drag-label={playlist.name}
      onClick={() => navigate({ name: "playlist", id: playlist.id })}
      className="group flex flex-col gap-3 rounded-lg bg-neutral-900/60 p-3 text-left transition-colors hover:bg-neutral-800"
    >
      <PlaylistCover artPaths={playlist.artPaths} />
      <div className="min-w-0">
        <div className="truncate text-sm font-bold text-white">{playlist.name}</div>
        <div className="truncate text-xs text-neutral-400">
          Playlist • {playlist.trackCount} song{playlist.trackCount === 1 ? "" : "s"}
        </div>
      </div>
    </button>
  );
}
