import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { Track } from "../lib/api";
import { useNav } from "../lib/nav";
import { usePlayback } from "../lib/playback";
import { useSettings } from "../lib/settings";
import PlaylistPicker from "./PlaylistPicker";

interface Props {
  track: Track;
  x: number;
  y: number;
  onClose: () => void;
  /** Present only inside a playlist. */
  onRemove?: () => void;
  /** Developer mode: asks the owner to open the "Inflate plays" dialog for this track. */
  onInflate?: () => void;
}

const item = "block w-full px-3 py-2 text-left text-sm text-neutral-200 hover:bg-white/10";

export default function TrackContextMenu({ track, x, y, onClose, onRemove, onInflate }: Props) {
  const pb = usePlayback();
  const { developerMode } = useSettings().settings;
  const { navigate } = useNav();
  const ref = useRef<HTMLDivElement>(null);
  const [picking, setPicking] = useState(false);
  const [pos, setPos] = useState({ left: x, top: y });

  // Keep the menu on screen (re-measured when switching to the playlist picker).
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const { width, height } = el.getBoundingClientRect();
    setPos({
      left: Math.max(8, Math.min(x, window.innerWidth - width - 8)),
      top: Math.max(8, Math.min(y, window.innerHeight - height - 8)),
    });
  }, [x, y, picking]);

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) onClose();
    };
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    const onWheel = (e: WheelEvent) => {
      // Scrolling the page closes the menu; scrolling the menu's own list must not.
      if (!ref.current?.contains(e.target as Node)) onClose();
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    window.addEventListener("blur", onClose);
    window.addEventListener("wheel", onWheel, { passive: true });
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("blur", onClose);
      window.removeEventListener("wheel", onWheel);
    };
  }, [onClose]);

  const run = (fn: () => void) => () => {
    onClose();
    fn();
  };

  return createPortal(
    <div
      ref={ref}
      role="menu"
      style={{ left: pos.left, top: pos.top }}
      onContextMenu={(e) => e.preventDefault()}
      className="fixed z-50 w-56 overflow-hidden rounded-md bg-neutral-800 py-1 shadow-xl ring-1 ring-white/10"
    >
      {picking ? (
        <>
          <button onClick={() => setPicking(false)} className={`${item} text-neutral-400`}>
            ← Back
          </button>
          <PlaylistPicker trackIds={[track.id]} onDone={onClose} />
        </>
      ) : (
        <>
          <button className={item} onClick={run(() => pb.playNext(track))}>
            Play next
          </button>
          <button className={item} onClick={run(() => pb.addToQueue(track))}>
            Add to queue
          </button>
          <button className={item} onClick={() => setPicking(true)}>
            Add to playlist ▸
          </button>
          {onRemove && (
            <button className={item} onClick={run(onRemove)}>
              Remove from this playlist
            </button>
          )}
          <div className="my-1 border-t border-neutral-700" />
          {track.artists.map((name) => (
            <button key={name} className={item} onClick={run(() => navigate({ name: "artist", artist: name }))}>
              {track.artists.length > 1 ? `Go to artist: ${name}` : "Go to artist"}
            </button>
          ))}
          <button
            className={item}
            onClick={run(() => navigate({ name: "album", album: track.album, artist: track.albumArtist }))}
          >
            Go to album
          </button>
          <button className={item} onClick={run(() => navigate({ name: "song", id: track.id }))}>
            Song details
          </button>
          {developerMode && onInflate && (
            <>
              <div className="my-1 border-t border-neutral-700" />
              <button className={item} onClick={run(onInflate)}>
                Inflate plays…
              </button>
            </>
          )}
        </>
      )}
    </div>,
    document.body,
  );
}
