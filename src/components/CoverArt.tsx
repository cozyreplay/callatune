import { artUrl } from "../lib/api";

interface Props {
  path: string | null | undefined;
  className?: string;
}

/** Cached album thumbnail with a neutral fallback tile when there is no art. */
export default function CoverArt({ path, className = "h-10 w-10" }: Props) {
  const src = artUrl(path ?? null);
  if (!src) {
    return <div className={`${className} shrink-0 rounded bg-neutral-800`} />;
  }
  return (
    <img
      src={src}
      alt=""
      loading="lazy"
      draggable={false}
      className={`${className} shrink-0 rounded object-cover`}
    />
  );
}
