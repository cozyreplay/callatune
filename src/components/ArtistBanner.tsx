import type { ReactNode } from "react";
import { artUrl } from "../lib/api";

/**
 * Spotify-style artist header: a wide banner image with the name over it (no avatar).
 * Without any image it falls back to a plain gradient.
 */
export default function ArtistBanner({
  name,
  imagePath,
  meta,
}: {
  name: string;
  imagePath: string | null;
  meta?: ReactNode;
}) {
  const src = artUrl(imagePath);
  return (
    <header className="relative flex h-72 items-end overflow-hidden bg-gradient-to-br from-neutral-600 to-neutral-900">
      {src && <img src={src} alt="" draggable={false} className="absolute inset-0 h-full w-full object-cover" />}
      <div className="absolute inset-0 bg-gradient-to-t from-black/80 via-black/20 to-transparent" />
      <div className="relative flex min-w-0 flex-col gap-2 px-6 pb-6">
        <span className="text-xs font-bold uppercase tracking-wider">Artist</span>
        <h2 className="truncate text-5xl font-extrabold leading-tight drop-shadow-lg lg:text-7xl">{name}</h2>
        {meta && <div className="text-sm text-neutral-200">{meta}</div>}
      </div>
    </header>
  );
}
