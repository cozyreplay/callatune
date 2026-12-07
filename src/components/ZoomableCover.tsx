import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { artUrl } from "../lib/api";
import CoverArt from "./CoverArt";

const SCALE_STEP = 0.25;
const MAX_SCALE = 2;

interface Props {
  path: string | null | undefined;
  className?: string;
}

/** CoverArt that opens a centered enlarged view on click; Esc or any click closes it. */
export default function ZoomableCover({ path, className }: Props) {
  const [open, setOpen] = useState(false);
  const [scale, setScale] = useState(1);
  const src = artUrl(path ?? null);

  const close = () => {
    setOpen(false);
    setScale(1);
  };

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOpen(false);
        setScale(1);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open]);

  if (!src) return <CoverArt path={path} className={className} />;

  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="shrink-0 cursor-zoom-in"
        aria-label="View cover art"
      >
        <CoverArt path={path} className={className} />
      </button>
      {open &&
        createPortal(
          <div
            className="fixed inset-0 z-100 flex cursor-zoom-out items-center justify-center overflow-hidden bg-black/80 p-8"
            onClick={close}
          >
            <img
              src={src}
              alt=""
              draggable={false}
              onClick={(e) => {
                e.stopPropagation();
                setScale((s) => Math.min(MAX_SCALE, +(s + SCALE_STEP).toFixed(2)));
              }}
              style={{ transform: `scale(${scale})` }}
              className={`max-h-full max-w-full rounded-lg object-contain shadow-2xl transition-transform duration-200 ${
                scale < MAX_SCALE ? "cursor-zoom-in" : "cursor-default"
              }`}
            />
          </div>,
          document.body,
        )}
    </>
  );
}
