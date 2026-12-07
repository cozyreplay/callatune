import { useCallback, useEffect, useRef, useState } from "react";
import ArtistNames from "../components/ArtistNames";
import CoverArt from "../components/CoverArt";
import { getLyrics, type LyricLine, type Lyrics as LyricsData, type Track } from "../lib/api";
import { usePlayback, usePosition } from "../lib/playback";
import { useScroller } from "../lib/scroll";
import { useDisplayTitle, useSettings } from "../lib/settings";

/** Progress arrives a few times a second; leaning forward keeps the highlight from trailing. */
const LEAD_MS = 200;

type Result =
  | { status: "loading" }
  | { status: "error"; message: string }
  | { status: "done"; lyrics: LyricsData | null };

/** Lyrics of the playing song; follows along as the queue advances. */
export default function Lyrics() {
  const { track } = usePlayback().state;
  const scroller = useScroller();

  // Each song starts from the top.
  useEffect(() => {
    scroller?.scrollTo({ top: 0 });
  }, [track?.id, scroller]);

  if (!track) {
    return (
      <div className="px-6 pt-2">
        <h2 className="text-3xl font-extrabold">Lyrics</h2>
        <p className="mt-3 text-sm text-neutral-400">Play a song to see its lyrics.</p>
      </div>
    );
  }
  return <SongLyrics key={track.id} track={track} />;
}

function SongLyrics({ track }: { track: Track }) {
  const displayTitle = useDisplayTitle();
  const { syncedLyrics } = useSettings().settings;
  const [result, setResult] = useState<Result>({ status: "loading" });
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let cancelled = false;
    setResult({ status: "loading" });
    // A short pause so skipping through songs doesn't send a request for each one.
    const timer = window.setTimeout(() => {
      getLyrics(track.id, attempt > 0).then(
        (lyrics) => !cancelled && setResult({ status: "done", lyrics }),
        (e) => !cancelled && setResult({ status: "error", message: String(e) }),
      );
    }, 300);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [track.id, attempt]);

  const lyrics = result.status === "done" ? result.lyrics : null;
  const synced = syncedLyrics ? lyrics?.synced : null;

  return (
    <div className="px-6 pb-8 pt-2">
      <div className="mb-8 flex items-center gap-4">
        <CoverArt path={track.artPath} className="h-16 w-16" />
        <div className="min-w-0">
          <h2 className="truncate text-2xl font-extrabold">{displayTitle(track.title)}</h2>
          <div className="flex text-sm text-neutral-400">
            <ArtistNames artists={track.artists} />
          </div>
        </div>
      </div>

      {result.status === "loading" && <p className="text-sm text-neutral-400">Looking for lyrics…</p>}
      {result.status === "error" && <p className="text-sm text-red-400">{result.message}</p>}
      {result.status === "done" && !lyrics && (
        <p className="text-sm text-neutral-400">No lyrics found for this song.</p>
      )}
      {lyrics &&
        (lyrics.instrumental ? (
          <p className="text-2xl font-bold text-neutral-300">♪ This song is instrumental.</p>
        ) : synced ? (
          <SyncedLines lines={synced} />
        ) : (
          <>
            {syncedLyrics && (
              <p className="mb-4 text-xs text-neutral-500">These lyrics aren't synced to the song.</p>
            )}
            <div className="max-w-3xl whitespace-pre-wrap text-2xl font-bold leading-relaxed">{lyrics.plain}</div>
          </>
        ))}

      {result.status !== "loading" && (
        <div className="mt-8 flex items-center gap-4 text-xs text-neutral-500">
          <button onClick={() => setAttempt((a) => a + 1)} className="font-bold hover:text-white">
            Search again
          </button>
          {lyrics && <span>Lyrics from LRCLIB</span>}
        </div>
      )}
    </div>
  );
}

/** Timed lines: the current one is highlighted and kept in view; clicking one seeks to it. */
function SyncedLines({ lines }: { lines: LyricLine[] }) {
  const { seek } = usePlayback();
  const position = usePosition();
  const scroller = useScroller();
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  // Scrolling by hand stops the auto-follow until asked to resume.
  const [following, setFollowing] = useState(true);

  let current = -1;
  while (current + 1 < lines.length && lines[current + 1].timeMs <= position + LEAD_MS) current++;

  const center = useCallback(
    (index: number) => {
      const line = refs.current[index];
      if (!scroller || !line) return;
      const box = scroller.getBoundingClientRect();
      const at = line.getBoundingClientRect();
      scroller.scrollBy({ top: at.top + at.height / 2 - (box.top + box.height / 2), behavior: "smooth" });
    },
    [scroller],
  );

  useEffect(() => {
    if (following) center(current);
  }, [current, following, center]);

  useEffect(() => {
    if (!scroller) return;
    const stop = () => setFollowing(false);
    // A press on the scroller itself (not its content) is on the scrollbar.
    const onPress = (e: PointerEvent) => e.target === scroller && stop();
    scroller.addEventListener("wheel", stop, { passive: true });
    scroller.addEventListener("touchmove", stop, { passive: true });
    scroller.addEventListener("pointerdown", onPress);
    return () => {
      scroller.removeEventListener("wheel", stop);
      scroller.removeEventListener("touchmove", stop);
      scroller.removeEventListener("pointerdown", onPress);
    };
  }, [scroller]);

  return (
    <div className="max-w-3xl">
      {lines.map((line, i) => (
        <button
          key={i}
          ref={(el) => {
            refs.current[i] = el;
          }}
          onClick={() => {
            seek(line.timeMs);
            setFollowing(true);
          }}
          aria-current={i === current}
          className={`block w-full py-1.5 text-left text-2xl font-bold transition-colors hover:text-white ${
            i === current ? "text-white" : i < current ? "text-neutral-500" : "text-neutral-400"
          }`}
        >
          <span data-drag-label={line.text || undefined}>{line.text || "♪"}</span>
        </button>
      ))}
      {!following && (
        <div className="pointer-events-none sticky bottom-4 flex justify-center">
          <button
            onClick={() => setFollowing(true)}
            className="pointer-events-auto rounded-full bg-white px-4 py-2 text-sm font-bold text-black shadow-lg hover:scale-105"
          >
            Sync lyrics
          </button>
        </div>
      )}
    </div>
  );
}
