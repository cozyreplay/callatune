import type { ArtistSummary } from "../lib/api";
import { useNav } from "../lib/nav";
import CoverArt from "./CoverArt";

interface Props {
  artist: ArtistSummary;
  /** Extra line under the subtitle, e.g. a chart position. */
  detail?: string;
}

export default function ArtistCard({ artist, detail }: Props) {
  const { navigate } = useNav();
  return (
    <button
      data-drag-label={artist.name}
      onClick={() => navigate({ name: "artist", artist: artist.name })}
      className="group flex min-w-0 flex-col gap-3 rounded-lg bg-neutral-900/60 p-3 text-left transition-colors hover:bg-neutral-800"
    >
      <CoverArt path={artist.artPath} className="aspect-square w-full !rounded-full" />
      <div className="min-w-0">
        <div className="truncate text-sm font-bold text-white">{artist.name}</div>
        <div className="truncate text-xs text-neutral-400">
          Artist • {artist.trackCount} song{artist.trackCount === 1 ? "" : "s"}
        </div>
        {detail && <div className="mt-1 truncate text-xs font-bold text-green-500">{detail}</div>}
      </div>
    </button>
  );
}
