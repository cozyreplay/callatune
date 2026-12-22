import type { AlbumSummary } from "../lib/api";
import { useNav } from "../lib/nav";
import { CertBadge } from "../lib/certifications";
import CoverArt from "./CoverArt";

/** Responsive grid for card collections. */
export const CARD_GRID = "grid grid-cols-[repeat(auto-fill,minmax(10rem,1fr))] gap-4";

interface Props {
  album: AlbumSummary;
  showArtist?: boolean;
  /** Extra line under the subtitle, e.g. a chart position. */
  detail?: string;
  /** All-time track listens; shows a certification badge when high enough. */
  totalPlays?: number;
}

export default function AlbumCard({ album, showArtist = true, detail, totalPlays }: Props) {
  const { navigate } = useNav();
  return (
    <button
      data-drag-label={`${album.album} • ${album.artist}`}
      onClick={() => navigate({ name: "album", album: album.album, artist: album.artist })}
      className="group flex min-w-0 flex-col gap-3 rounded-lg bg-neutral-900/60 p-3 text-left transition-colors hover:bg-neutral-800"
    >
      <CoverArt path={album.artPath} className="aspect-square w-full" />
      <div className="min-w-0">
        <div className="truncate text-sm font-bold text-white">{album.album}</div>
        <div className="truncate text-xs text-neutral-400">
          {album.year ? `${album.year} • ` : ""}
          {showArtist ? album.artist : `${album.trackCount} song${album.trackCount === 1 ? "" : "s"}`}
        </div>
        {detail && <div className="mt-1 truncate text-xs font-bold text-green-500">{detail}</div>}
        {totalPlays !== undefined && (
          <CertBadge kind="album" plays={totalPlays} trackCount={album.trackCount} className="mt-1.5" />
        )}
      </div>
    </button>
  );
}
