import type { ReactNode } from "react";
import { useNav, type Route } from "../lib/nav";

/** Inline text link that navigates inside the app. */
export function NavLink({
  to,
  className = "",
  dragLabel,
  children,
}: {
  to: Route;
  className?: string;
  /** What dragging the link carries; defaults to its text. */
  dragLabel?: string;
  children: ReactNode;
}) {
  const { navigate } = useNav();
  return (
    <button
      type="button"
      data-drag-label={dragLabel ?? (typeof children === "string" ? children : undefined)}
      onClick={(e) => {
        e.stopPropagation();
        navigate(to);
      }}
      onDoubleClick={(e) => e.stopPropagation()}
      className={`truncate text-left hover:text-white hover:underline ${className}`}
    >
      {children}
    </button>
  );
}

export const ArtistLink = ({ name, className }: { name: string; className?: string }) => (
  <NavLink to={{ name: "artist", artist: name }} className={className}>
    {name}
  </NavLink>
);

export const AlbumLink = ({ album, artist, className }: { album: string; artist: string; className?: string }) => (
  <NavLink to={{ name: "album", album, artist }} className={className}>
    {album}
  </NavLink>
);
