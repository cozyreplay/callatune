import { ArtistLink } from "./EntityLink";

/** Every artist of a track as its own link, comma-separated. */
export default function ArtistNames({ artists, className }: { artists: string[]; className?: string }) {
  return (
    <span className="flex min-w-0 items-baseline">
      {artists.map((name, i) => (
        <span key={name} className="flex min-w-0 shrink items-baseline">
          {i > 0 && <span className="shrink-0 pr-1">,</span>}
          <ArtistLink name={name} className={className} />
        </span>
      ))}
    </span>
  );
}
