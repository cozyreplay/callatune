import { useState } from "react";
import CoverArt from "../components/CoverArt";
import Slider from "../components/Slider";
import { PlaybackProvider, usePlayback, usePosition } from "../lib/playback";
import { SettingsProvider, useDisplayTitle } from "../lib/settings";
import { closeMiniPlayer, expandMainWindow, formatDuration } from "../lib/api";

const ctl = "flex h-8 w-8 items-center justify-center text-neutral-300 transition-colors hover:text-white disabled:text-neutral-600";
const topBtn = "flex h-6 w-6 items-center justify-center rounded text-neutral-400 hover:bg-white/10 hover:text-white";

const clock = (ms: number) => formatDuration(Math.floor(ms / 1000) * 1000);

/** The compact always-on-top window: cover art, track info and basic controls. */
function Mini() {
  const pb = usePlayback();
  const displayTitle = useDisplayTitle();
  const { track, status } = pb.state;
  const positionMs = usePosition();
  const [dragMs, setDragMs] = useState<number | null>(null);
  const hasTrack = track !== null;
  const length = Math.max(track?.durationMs ?? 0, positionMs);

  return (
    <div
      data-tauri-drag-region
      className="flex h-screen select-none items-center gap-3 overflow-hidden border border-neutral-700 bg-neutral-900 p-3 text-white"
    >
      <CoverArt path={track?.artPath} className="pointer-events-none h-[104px] w-[104px]" />
      <div data-tauri-drag-region className="flex h-full min-w-0 flex-1 flex-col justify-between">
        <div data-tauri-drag-region className="flex items-start gap-1">
          <div data-tauri-drag-region className="min-w-0 flex-1">
            <div data-tauri-drag-region className="truncate text-sm font-bold" title={track?.title}>
              {track ? displayTitle(track.title) : "Nothing playing"}
            </div>
            <div data-tauri-drag-region className="truncate text-xs text-neutral-400">
              {track ? track.artists.join(", ") : "Pick a song in CallaTune"}
            </div>
          </div>
          <button onClick={() => void expandMainWindow()} aria-label="Open CallaTune" title="Open CallaTune" className={topBtn}>
            <svg viewBox="0 0 24 24" className="h-4 w-4 fill-none stroke-current" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
              <path d="M14 4h6v6M20 4l-8 8M10 20H4v-6" />
              <path d="M4 20l7-7" />
            </svg>
          </button>
          <button onClick={() => void closeMiniPlayer()} aria-label="Hide mini player" title="Hide mini player" className={topBtn}>
            <svg viewBox="0 0 24 24" className="h-4 w-4 fill-none stroke-current" strokeWidth="2" strokeLinecap="round">
              <path d="M6 6l12 12M18 6 6 18" />
            </svg>
          </button>
        </div>

        <div data-tauri-drag-region className="flex items-center justify-center gap-3">
          <button onClick={pb.prev} disabled={!hasTrack} aria-label="Previous" title="Previous" className={ctl}>
            <svg viewBox="0 0 24 24" className="h-6 w-6 fill-current"><path d="M6 6h2v12H6zm3.5 6 8.5 6V6z" /></svg>
          </button>
          <button
            onClick={pb.togglePlay}
            disabled={!hasTrack}
            aria-label={status === "playing" ? "Pause" : "Play"}
            title={status === "playing" ? "Pause" : "Play"}
            className="flex h-9 w-9 items-center justify-center rounded-full bg-white text-black transition-transform hover:scale-105 disabled:bg-white/40 disabled:hover:scale-100"
          >
            {status === "playing" ? (
              <svg viewBox="0 0 24 24" className="h-5 w-5 fill-current"><path d="M6 5h4v14H6zm8 0h4v14h-4z" /></svg>
            ) : (
              <svg viewBox="0 0 24 24" className="h-5 w-5 fill-current"><path d="M8 5v14l11-7z" /></svg>
            )}
          </button>
          <button onClick={pb.next} disabled={!hasTrack} aria-label="Next" title="Next" className={ctl}>
            <svg viewBox="0 0 24 24" className="h-6 w-6 fill-current"><path d="M16 6h2v12h-2zM6 18l8.5-6L6 6z" /></svg>
          </button>
        </div>

        {/* Keyed so a drag in progress can't carry over to another song. */}
        <div key={track?.id} className="flex items-center gap-2 text-[10px] tabular-nums text-neutral-400">
          <span className="w-8 text-right">{clock(dragMs ?? positionMs)}</span>
          <Slider
            label="Seek"
            value={positionMs}
            max={length}
            step={5000}
            disabled={!hasTrack}
            format={clock}
            onCommit={pb.seek}
            onDragChange={setDragMs}
            className="flex-1"
          />
          <span className="w-8">{formatDuration(length)}</span>
        </div>
      </div>
    </div>
  );
}

export default function MiniPlayer() {
  return (
    <SettingsProvider>
      <PlaybackProvider tracks={[]} restore={false}>
        <Mini />
      </PlaybackProvider>
    </SettingsProvider>
  );
}
