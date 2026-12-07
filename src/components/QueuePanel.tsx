import { useEffect, useRef } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import CoverArt from "./CoverArt";
import ArtistNames from "./ArtistNames";
import { useDisplayTitle } from "../lib/settings";
import { usePlayback } from "../lib/playback";

const ROW = 56;

/** Right-hand queue panel: the whole queue with the playing entry highlighted. */
export default function QueuePanel({ onClose }: { onClose: () => void }) {
  const pb = usePlayback();
  const displayTitle = useDisplayTitle();
  const { ids, currentIndex } = pb.queue;
  const parentRef = useRef<HTMLDivElement>(null);

  const virtualizer = useVirtualizer({
    count: ids.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => ROW,
    overscan: 8,
  });

  // Keep the playing entry in view as playback advances.
  useEffect(() => {
    if (currentIndex !== null) virtualizer.scrollToIndex(currentIndex, { align: "auto" });
  }, [currentIndex, virtualizer]);

  const upcoming = currentIndex === null ? ids.length : ids.length - currentIndex - 1;

  return (
    <aside className="flex w-80 shrink-0 flex-col rounded-lg bg-neutral-900">
      <div className="flex items-center justify-between px-4 pb-2 pt-4">
        <h2 className="text-lg font-bold">Queue</h2>
        <div className="flex items-center gap-3 text-sm">
          <button
            onClick={pb.clearQueue}
            disabled={upcoming <= 0}
            className="text-neutral-400 hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
          >
            Clear next
          </button>
          <button onClick={onClose} aria-label="Close queue" className="text-neutral-400 hover:text-white">
            ✕
          </button>
        </div>
      </div>

      {ids.length === 0 ? (
        <p className="px-4 pt-6 text-sm text-neutral-400">
          Nothing queued. Double-click a song in Your Library to start playing.
        </p>
      ) : (
        <div ref={parentRef} className="min-h-0 flex-1 overflow-y-auto px-2 pb-2">
          <div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
            {virtualizer.getVirtualItems().map((v) => {
              const track = pb.trackById.get(ids[v.index]);
              const isCurrent = v.index === currentIndex;
              return (
                <div
                  key={`${v.index}-${ids[v.index]}`}
                  style={{ position: "absolute", top: 0, left: 0, width: "100%", height: ROW, transform: `translateY(${v.start}px)` }}
                  data-drag-label={track && `${displayTitle(track.title)} • ${track.artists.join(", ")}`}
                  onDoubleClick={() => pb.jumpTo(v.index)}
                  className="group flex items-center gap-3 rounded-md px-2 hover:bg-white/10"
                >
                  <CoverArt path={track?.artPath} />
                  <div className="min-w-0 flex-1">
                    <div className={`truncate text-sm ${isCurrent ? "font-semibold text-green-500" : "text-white"}`}>
                      {track ? displayTitle(track.title) : "Unknown track"}
                    </div>
                    {track && (
                      <div className="flex text-xs text-neutral-400">
                        <ArtistNames artists={track.artists} />
                      </div>
                    )}
                  </div>
                  {!isCurrent && (
                    <button
                      onClick={() => pb.removeFromQueue(v.index)}
                      aria-label="Remove from queue"
                      className="hidden text-neutral-400 hover:text-white group-hover:block"
                    >
                      ✕
                    </button>
                  )}
                </div>
              );
            })}
          </div>
        </div>
      )}
    </aside>
  );
}
