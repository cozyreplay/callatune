import { useEffect, useState } from "react";
import CoverArt from "./CoverArt";
import Slider from "./Slider";
import ArtistNames from "./ArtistNames";
import { NavLink } from "./EntityLink";
import { useDisplayTitle, useSettings } from "../lib/settings";
import { useNav } from "../lib/nav";
import { formatDuration, openMiniPlayer } from "../lib/api";
import { usePlayback, usePosition } from "../lib/playback";
import { SHORTCUTS, usePlaybackShortcuts } from "../lib/shortcuts";

interface Props {
  queueOpen: boolean;
  onToggleQueue: () => void;
}

const iconBtn = "flex h-8 w-8 items-center justify-center transition-colors";

export default function NowPlayingBar({ queueOpen, onToggleQueue }: Props) {
  const pb = usePlayback();
  const displayTitle = useDisplayTitle();
  const { track, status, volume } = pb.state;
  const { volumeStep, miniEnabled } = useSettings().settings;
  const { shuffle, repeat } = pb.queue;
  const hasTrack = track !== null;
  const [helpOpen, setHelpOpen] = useState(false);
  const { route, navigate, back, canBack } = useNav();
  const lyricsOpen = route.name === "lyrics";
  const toggleLyrics = () => {
    if (!lyricsOpen) navigate({ name: "lyrics" });
    else if (canBack) back();
  };
  usePlaybackShortcuts({ toggleQueue: onToggleQueue, toggleLyrics, toggleHelp: () => setHelpOpen((o) => !o) });

  return (
    <footer className="grid h-24 shrink-0 grid-cols-[1fr_minmax(0,2fr)_1fr] items-center gap-4 bg-black px-4">
      {/* Track info */}
      <div className="flex min-w-0 items-center gap-3">
        <CoverArt path={track?.artPath} className="h-14 w-14" />
        {track ? (
          <div className="min-w-0">
            <div className="flex">
              <NavLink
                to={{ name: "song", id: track.id }}
                dragLabel={`${displayTitle(track.title)} • ${track.artists.join(", ")}`}
                className="text-sm font-medium text-white"
              >
                {displayTitle(track.title)}
              </NavLink>
            </div>
            <div className="flex text-xs text-neutral-400">
              <ArtistNames artists={track.artists} />
            </div>
          </div>
        ) : (
          <div className="text-sm text-neutral-400">Nothing playing</div>
        )}
      </div>

      {/* Transport + progress */}
      <div className="flex flex-col items-center gap-1">
        <div className="flex items-center gap-3">
          <button
            onClick={pb.toggleShuffle}
            aria-label="Shuffle"
            title="Shuffle (S)"
            aria-pressed={shuffle}
            className={`${iconBtn} ${shuffle ? "text-green-500" : "text-neutral-400 hover:text-white"}`}
          >
            <svg viewBox="0 0 24 24" className="h-5 w-5 fill-current">
              <path d="M10.59 9.17 5.41 4 4 5.41l5.17 5.17 1.42-1.41zM14.5 4l2.04 2.04L4 18.59 5.41 20 17.96 7.46 20 9.5V4h-5.5zm.33 9.41-1.41 1.41 3.13 3.13L14.5 20H20v-5.5l-2.04 2.04-3.13-3.13z" />
            </svg>
          </button>
          <button
            onClick={pb.prev}
            disabled={!hasTrack}
            aria-label="Previous"
            title="Previous (Ctrl+←)"
            className={`${iconBtn} text-neutral-300 hover:text-white disabled:cursor-not-allowed disabled:text-neutral-600`}
          >
            <svg viewBox="0 0 24 24" className="h-6 w-6 fill-current"><path d="M6 6h2v12H6zm3.5 6 8.5 6V6z" /></svg>
          </button>
          <button
            onClick={pb.togglePlay}
            disabled={!hasTrack}
            aria-label={status === "playing" ? "Pause" : "Play"}
            title={status === "playing" ? "Pause (Space)" : "Play (Space)"}
            className="flex h-9 w-9 items-center justify-center rounded-full bg-white text-black transition-transform hover:scale-105 disabled:cursor-not-allowed disabled:bg-white/40 disabled:hover:scale-100"
          >
            {status === "playing" ? (
              <svg viewBox="0 0 24 24" className="h-5 w-5 fill-current"><path d="M6 5h4v14H6zm8 0h4v14h-4z" /></svg>
            ) : (
              <svg viewBox="0 0 24 24" className="h-5 w-5 fill-current"><path d="M8 5v14l11-7z" /></svg>
            )}
          </button>
          <button
            onClick={pb.next}
            disabled={!hasTrack}
            aria-label="Next"
            title="Next (Ctrl+→)"
            className={`${iconBtn} text-neutral-300 hover:text-white disabled:cursor-not-allowed disabled:text-neutral-600`}
          >
            <svg viewBox="0 0 24 24" className="h-6 w-6 fill-current"><path d="M16 6h2v12h-2zM6 18l8.5-6L6 6z" /></svg>
          </button>
          <button
            onClick={pb.cycleRepeat}
            aria-label={`Repeat: ${repeat}`}
            title={`Repeat: ${repeat} (R)`}
            aria-pressed={repeat !== "off"}
            className={`${iconBtn} relative ${repeat !== "off" ? "text-green-500" : "text-neutral-400 hover:text-white"}`}
          >
            <svg viewBox="0 0 24 24" className="h-5 w-5 fill-current">
              <path d="M7 7h10v3l4-4-4-4v3H5v6h2V7zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2v4z" />
            </svg>
            {repeat === "one" && (
              <span className="absolute -right-0.5 -top-0.5 text-[10px] font-bold leading-none">1</span>
            )}
          </button>
        </div>
        {/* Keyed so a drag in progress can't carry over to another song. */}
        <SeekBar key={track?.id} durationMs={track?.durationMs ?? 0} disabled={!hasTrack} onSeek={pb.seek} />
      </div>

      {/* Queue + volume */}
      <div className="flex items-center justify-end gap-3">
        {pb.error && (
          <span className="max-w-48 truncate text-xs text-red-400" title={pb.error}>
            {pb.error}
          </span>
        )}
        <ShortcutHelp open={helpOpen} onChange={setHelpOpen} />
        <button
          onClick={toggleLyrics}
          aria-label="Lyrics"
          title="Lyrics (Y)"
          aria-pressed={lyricsOpen}
          className={`${iconBtn} ${lyricsOpen ? "text-green-500" : "text-neutral-400 hover:text-white"}`}
        >
          <svg viewBox="0 0 24 24" className="h-5 w-5 fill-none stroke-current" strokeWidth="2" strokeLinecap="round">
            <rect x="9" y="3" width="6" height="11" rx="3" />
            <path d="M5 11a7 7 0 0 0 14 0M12 18v3" />
          </svg>
        </button>
        <button
          onClick={onToggleQueue}
          aria-label="Queue"
          title="Queue (Q)"
          aria-pressed={queueOpen}
          className={`${iconBtn} ${queueOpen ? "text-green-500" : "text-neutral-400 hover:text-white"}`}
        >
          <svg viewBox="0 0 24 24" className="h-5 w-5 fill-current">
            <path d="M3 13h12v-2H3v2zm0-7v2h12V6H3zm0 12h8v-2H3v2zm14-6v6l5-3-5-3z" />
          </svg>
        </button>
        {miniEnabled && (
          <button
            onClick={() => void openMiniPlayer().catch(() => {})}
            aria-label="Mini player"
            title="Switch to mini player"
            className={`${iconBtn} text-neutral-400 hover:text-white`}
          >
            <svg viewBox="0 0 24 24" className="h-5 w-5 fill-current">
              <path d="M19 11h-8v6h8v-6zm4 8V4.98C23 3.88 22.1 3 21 3H3c-1.1 0-2 .88-2 1.98V19c0 1.1.9 2 2 2h18c1.1 0 2-.9 2-2zm-2 .02H3V4.97h18v14.05z" />
            </svg>
          </button>
        )}
        <div className="flex items-center gap-1">
          <button
            onClick={pb.toggleMute}
            aria-label={volume === 0 ? "Unmute" : "Mute"}
            title={volume === 0 ? "Unmute (M)" : "Mute (M)"}
            className={`${iconBtn} text-neutral-400 hover:text-white`}
          >
            <svg viewBox="0 0 24 24" className="h-5 w-5 fill-current">
              <path d="M3 9v6h4l5 5V4L7 9H3z" />
              {volume === 0 ? (
                <path d="m14.4 9.8 1.4-1.4 2.2 2.2 2.2-2.2 1.4 1.4-2.2 2.2 2.2 2.2-1.4 1.4-2.2-2.2-2.2 2.2-1.4-1.4 2.2-2.2z" />
              ) : (
                <>
                  <path d="M16.5 12A4.5 4.5 0 0 0 14 8v8a4.5 4.5 0 0 0 2.5-4z" />
                  {volume > 0.5 && <path d="M14 3.2v2.1a7 7 0 0 1 0 13.4v2.1a9 9 0 0 0 0-17.6z" />}
                </>
              )}
            </svg>
          </button>
          <Slider
            label="Volume"
            value={volume * 100}
            max={100}
            step={volumeStep}
            wheel
            format={(v) => `${Math.round(v)}%`}
            onScrub={(v) => pb.setVolume(v / 100)}
            onCommit={(v) => pb.setVolume(v / 100)}
            className="w-24"
          />
        </div>
      </div>
    </footer>
  );
}

/** Whole seconds only: the clock turns over when a second has actually passed. */
const clock = (ms: number) => formatDuration(Math.floor(ms / 1000) * 1000);

/** Elapsed time, progress slider and total (or, after a click, remaining) time. */
function SeekBar({
  durationMs,
  disabled,
  onSeek,
}: {
  durationMs: number;
  disabled: boolean;
  onSeek: (ms: number) => void;
}) {
  const positionMs = usePosition();
  const [dragMs, setDragMs] = useState<number | null>(null);
  const [showRemaining, setShowRemaining] = useState(false);
  // Some files run longer than their tags say; stretch rather than freeze the clock.
  const length = Math.max(durationMs, positionMs);
  const shown = dragMs ?? positionMs;

  return (
    <div className="flex w-full max-w-xl items-center gap-2 text-xs tabular-nums text-neutral-400">
      <span className="w-12 text-right">{clock(shown)}</span>
      <Slider
        label="Seek"
        value={positionMs}
        max={length}
        step={5000}
        disabled={disabled}
        format={clock}
        onCommit={onSeek}
        onDragChange={setDragMs}
        className="flex-1"
      />
      <button
        onClick={() => setShowRemaining((r) => !r)}
        disabled={disabled}
        title={showRemaining ? "Show total time" : "Show time remaining"}
        className="w-12 text-left enabled:hover:text-white"
      >
        {showRemaining ? `-${clock(length - shown)}` : formatDuration(length)}
      </button>
    </div>
  );
}

/** The keyboard shortcut list, opened from its button or with "?". */
function ShortcutHelp({ open, onChange }: { open: boolean; onChange: (open: boolean) => void }) {
  useEffect(() => {
    if (!open) return;
    const close = (e: Event) => {
      if (e instanceof KeyboardEvent ? e.key !== "Escape" : (e.target as Element).closest("[data-shortcuts]")) return;
      onChange(false);
    };
    window.addEventListener("keydown", close);
    window.addEventListener("pointerdown", close);
    return () => {
      window.removeEventListener("keydown", close);
      window.removeEventListener("pointerdown", close);
    };
  }, [open, onChange]);

  return (
    <div data-shortcuts className="relative">
      <button
        onClick={() => onChange(!open)}
        aria-label="Keyboard shortcuts"
        aria-expanded={open}
        title="Keyboard shortcuts (?)"
        className={`${iconBtn} ${open ? "text-green-500" : "text-neutral-400 hover:text-white"}`}
      >
        <svg viewBox="0 0 24 24" className="h-5 w-5 fill-current">
          <path d="M20 5H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2zM11 8h2v2h-2zm0 3h2v2h-2zM8 8h2v2H8zm0 3h2v2H8zm-1 2H5v-2h2zm0-3H5V8h2zm9 7H8v-2h8zm0-4h-2v-2h2zm0-3h-2V8h2zm3 3h-2v-2h2zm0-3h-2V8h2z" />
        </svg>
      </button>
      {open && (
        <div className="absolute bottom-12 right-0 z-40 w-80 rounded-lg bg-neutral-800 p-4 shadow-2xl">
          <h3 className="mb-2 text-sm font-bold">Keyboard shortcuts</h3>
          <dl className="space-y-1.5 text-xs">
            {SHORTCUTS.map(([keys, action]) => (
              <div key={keys} className="flex justify-between gap-3">
                <dt className="text-neutral-300">{action}</dt>
                <dd className="shrink-0 font-mono text-neutral-400">{keys}</dd>
              </div>
            ))}
          </dl>
        </div>
      )}
    </div>
  );
}
