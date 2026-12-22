import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import * as api from "./api";
import type {
  PlaybackErrorEvent,
  PlaybackState,
  QueueSnapshot,
  RepeatMode,
  Track,
} from "./api";

interface PlaybackContextValue {
  state: PlaybackState;
  queue: QueueSnapshot;
  /** Library lookup so the id-only queue can be shown as tracks. */
  trackById: Map<number, Track>;
  error: string | null;
  /** Play `tracks` as the queue, starting at `index`. */
  playContext: (tracks: Track[], index: number) => void;
  togglePlay: () => void;
  next: () => void;
  prev: () => void;
  seek: (ms: number) => void;
  /** Seek relative to where playback is now. */
  seekBy: (deltaMs: number) => void;
  setVolume: (v: number) => void;
  toggleMute: () => void;
  toggleShuffle: () => void;
  cycleRepeat: () => void;
  addToQueue: (t: Track) => void;
  playNext: (t: Track) => void;
  removeFromQueue: (index: number) => void;
  clearQueue: () => void;
  jumpTo: (index: number) => void;
}

const INITIAL_STATE: PlaybackState = { status: "stopped", track: null, positionMs: 0, volume: 1, seekSeq: 0 };
const VOLUME_KEY = "callatune.volume";
const INITIAL_QUEUE: QueueSnapshot = { ids: [], currentIndex: null, shuffle: false, repeat: "off" };

const PlaybackContext = createContext<PlaybackContextValue | null>(null);
/** Progress ticks arrive ~4x/s; keeping them in their own context avoids re-rendering the app. */
const PositionContext = createContext(0);

const NEXT_REPEAT: Record<RepeatMode, RepeatMode> = { off: "all", all: "one", one: "off" };

export function PlaybackProvider({
  tracks,
  restore = true,
  children,
}: {
  tracks: Track[];
  /** Restore the saved volume / shuffle / repeat on a fresh launch (the main window does this). */
  restore?: boolean;
  children: ReactNode;
}) {
  const [state, setState] = useState<PlaybackState>(INITIAL_STATE);
  const [queue, setQueue] = useState<QueueSnapshot>(INITIAL_QUEUE);
  const [positionMs, setPositionMs] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const errorTimer = useRef<number | undefined>(undefined);
  // Refs so that rapid input (held keys, dragging) always builds on the latest values.
  const positionRef = useRef(0);
  const lastSeek = useRef(0);
  const stateRef = useRef(state);
  stateRef.current = state;
  const unmutedVolume = useRef(1);

  const showPosition = (ms: number) => {
    positionRef.current = ms;
    setPositionMs(ms);
  };

  useEffect(() => {
    let cancelled = false;
    let unlisteners: UnlistenFn[] = [];

    // Positions sent before the engine handled our latest seek would make the bar jump back.
    const receivePosition = (p: { positionMs: number; seekSeq: number }) => {
      if (p.seekSeq >= lastSeek.current) showPosition(p.positionMs);
    };

    (async () => {
      const fns = await Promise.all([
        listen<PlaybackState>("playback://state", (e) => {
          setState(e.payload);
          receivePosition(e.payload);
        }),
        listen<{ positionMs: number; seekSeq: number }>("playback://progress", (e) =>
          receivePosition(e.payload),
        ),
        // Volume changed from the desktop's media widget: remember it like one set here.
        listen<number>("playback://volume", (e) => localStorage.setItem(VOLUME_KEY, String(e.payload))),
        listen<QueueSnapshot>("queue://changed", (e) => setQueue(e.payload)),
        listen<PlaybackErrorEvent>("playback://error", (e) => {
          setError(e.payload.message);
          window.clearTimeout(errorTimer.current);
          errorTimer.current = window.setTimeout(() => setError(null), 6000);
        }),
      ]);
      if (cancelled) {
        fns.forEach((f) => f());
        return;
      }
      unlisteners = fns;

      // Hydrate after subscribing so no update is missed (e.g. after a webview reload).
      const [s, q] = await Promise.all([api.getPlaybackState(), api.getQueue()]);
      if (cancelled) return;
      setState(s);
      receivePosition(s);
      setQueue(q);

      // The engine starts at full volume; restore the last one on a fresh launch.
      if (!restore) return;
      const saved = Number(localStorage.getItem(VOLUME_KEY) ?? NaN);
      if (!s.track && saved >= 0 && saved <= 1) await api.setVolume(saved);

      // Likewise shuffle and repeat, unless the user turned that off.
      if (!s.track) {
        const raw = await api.getSettings();
        if (cancelled || raw.rememberModes === "false") return;
        if (raw.shuffle === "true") await api.setShuffle(true);
        if (raw.repeat === "all" || raw.repeat === "one") await api.setRepeat(raw.repeat);
      }
    })().catch((e) => console.error("playback init failed", e));

    return () => {
      cancelled = true;
      window.clearTimeout(errorTimer.current);
      unlisteners.forEach((f) => f());
    };
  }, []);

  const trackById = useMemo(() => new Map(tracks.map((t) => [t.id, t])), [tracks]);

  const value = useMemo<PlaybackContextValue>(() => {
    const seek = (ms: number) => {
      const track = stateRef.current.track;
      if (!track) return;
      // A file can run longer than its tags claim, so never clamp below where we already are.
      const end = Math.max(track.durationMs, positionRef.current);
      const target = Math.round(Math.min(Math.max(ms, 0), end));
      lastSeek.current = Math.max(Date.now(), lastSeek.current + 1);
      showPosition(target);
      void api.seek(target, lastSeek.current);
    };
    const setVolume = (v: number) => {
      const volume = Math.min(Math.max(v, 0), 1);
      stateRef.current = { ...stateRef.current, volume };
      setState(stateRef.current);
      localStorage.setItem(VOLUME_KEY, String(volume));
      void api.setVolume(volume);
    };
    return {
      state,
      queue,
      trackById,
      error,
      playContext: (list, index) => {
        void api.playTracks(
          list.map((t) => t.id),
          index,
        );
      },
      togglePlay: () => {
        if (state.status === "playing") void api.pause();
        else void api.resume();
      },
      next: () => void api.nextTrack(),
      prev: () => void api.prevTrack(),
      seek,
      seekBy: (delta) => seek(positionRef.current + delta),
      setVolume,
      toggleMute: () => {
        const { volume } = stateRef.current;
        if (volume > 0) {
          unmutedVolume.current = volume;
          setVolume(0);
        } else setVolume(unmutedVolume.current);
      },
      toggleShuffle: () => {
        void api.setShuffle(!queue.shuffle);
        void api.setSetting("shuffle", String(!queue.shuffle)).catch(() => {});
      },
      cycleRepeat: () => {
        const mode = NEXT_REPEAT[queue.repeat];
        void api.setRepeat(mode);
        void api.setSetting("repeat", mode).catch(() => {});
      },
      addToQueue: (t) => void api.queueAdd([t.id]),
      playNext: (t) => void api.queuePlayNext([t.id]),
      removeFromQueue: (i) => void api.queueRemove(i),
      clearQueue: () => void api.queueClear(),
      jumpTo: (i) => void api.queueJump(i),
    };
  }, [state, queue, trackById, error]);

  return (
    <PlaybackContext.Provider value={value}>
      <PositionContext.Provider value={positionMs}>{children}</PositionContext.Provider>
    </PlaybackContext.Provider>
  );
}

export function usePlayback(): PlaybackContextValue {
  const ctx = useContext(PlaybackContext);
  if (!ctx) throw new Error("usePlayback must be used inside <PlaybackProvider>");
  return ctx;
}

export const usePosition = () => useContext(PositionContext);
