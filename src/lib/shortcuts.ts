/** App-wide keyboard shortcuts for playback. */
import { useEffect, useRef } from "react";
import { usePlayback } from "./playback";
import { useSettings } from "./settings";

export const SHORTCUTS: [keys: string, action: string][] = [
  ["Space / K", "Play or pause"],
  ["← / →", "Back or forward a few seconds (set in Settings)"],
  ["J / L", "Back or forward twice as far"],
  ["0 – 9", "Jump to 0% – 90% of the song"],
  ["Ctrl + ← / →", "Previous or next song"],
  ["Ctrl + ↑ / ↓", "Volume up or down"],
  ["M", "Mute or unmute"],
  ["S", "Shuffle"],
  ["R", "Repeat"],
  ["Q", "Show or hide the queue"],
  ["Y", "Show or hide lyrics"],
  ["?", "Show or hide this list"],
];

/** Keys typed here belong to the field. */
const TYPING = "input, textarea, select, [contenteditable='true']";

export function usePlaybackShortcuts(ui: { toggleQueue: () => void; toggleLyrics: () => void; toggleHelp: () => void }) {
  const pb = usePlayback();
  const { volumeStep, seekStepSeconds } = useSettings().settings;
  // One listener for the app's lifetime that always sees the latest state.
  const latest = useRef({ pb, ui, volumeStep, seekStepSeconds });
  latest.current = { pb, ui, volumeStep, seekStepSeconds };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // Alt is navigation (see nav.tsx); a focused slider or other handler may have taken the key.
      if (e.defaultPrevented || e.altKey || e.metaKey || e.isComposing) return;
      if (e.target instanceof Element && e.target.closest(TYPING)) return;
      if (document.querySelector("[aria-modal='true']")) return;

      const { pb, ui, volumeStep, seekStepSeconds } = latest.current;
      const seekMs = seekStepSeconds * 1000;
      const { track, volume } = pb.state;
      const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;
      /** For actions that shouldn't machine-gun while the key is held. */
      const once = (fn: () => void) => () => {
        if (!e.repeat) fn();
      };
      const withTrack = (fn: () => void) => (track ? fn : undefined);

      let action: (() => void) | undefined;
      if (e.ctrlKey) {
        action = {
          ArrowLeft: withTrack(once(pb.prev)),
          ArrowRight: withTrack(once(pb.next)),
          ArrowUp: () => pb.setVolume(volume + volumeStep / 100),
          ArrowDown: () => pb.setVolume(volume - volumeStep / 100),
        }[key];
      } else if (/^[0-9]$/.test(key)) {
        action = track ? () => pb.seek((track.durationMs * Number(key)) / 10) : undefined;
      } else {
        const playPause = withTrack(once(pb.togglePlay));
        action = {
          " ": playPause,
          k: playPause,
          ArrowLeft: withTrack(() => pb.seekBy(-seekMs)),
          ArrowRight: withTrack(() => pb.seekBy(seekMs)),
          j: withTrack(() => pb.seekBy(-seekMs * 2)),
          l: withTrack(() => pb.seekBy(seekMs * 2)),
          m: once(pb.toggleMute),
          s: once(pb.toggleShuffle),
          r: once(pb.cycleRepeat),
          q: once(ui.toggleQueue),
          y: once(ui.toggleLyrics),
          "?": once(ui.toggleHelp),
        }[key];
      }

      if (!action) return;
      // Stops the page scrolling, and Space from also pressing whatever button has focus.
      e.preventDefault();
      action();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}
