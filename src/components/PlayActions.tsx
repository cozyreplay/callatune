import { playTracks, setShuffle, type Track } from "../lib/api";
import { usePlayback } from "../lib/playback";

interface Props {
  tracks: Track[];
  /** When given, Play queues exactly this order (turning shuffle off) instead of `tracks`. */
  playOrder?: Track[];
}

/** Big green Play button plus Shuffle, for album / artist / playlist headers. */
export default function PlayActions({ tracks, playOrder }: Props) {
  const pb = usePlayback();
  const disabled = tracks.length === 0;

  const play = async () => {
    if (!playOrder) return pb.playContext(tracks, 0);
    // Await so Skip follows the order shown, even if shuffle was left on.
    await setShuffle(false);
    pb.playContext(playOrder, 0);
  };

  const shuffle = async () => {
    // Await so shuffle is on before the queue is built.
    await setShuffle(true);
    await playTracks(
      tracks.map((t) => t.id),
      Math.floor(Math.random() * tracks.length),
    );
  };

  return (
    <div className="flex items-center gap-3">
      <button
        onClick={() => void play()}
        disabled={disabled}
        aria-label="Play"
        className="flex h-14 w-14 items-center justify-center rounded-full bg-green-500 text-black transition-transform hover:scale-105 disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:scale-100"
      >
        <svg viewBox="0 0 24 24" className="h-7 w-7 fill-current">
          <path d="M8 5v14l11-7z" />
        </svg>
      </button>
      <button
        onClick={() => void shuffle()}
        disabled={disabled}
        className="rounded-full border border-neutral-500 px-4 py-2 text-sm font-bold text-white transition-colors hover:border-white disabled:cursor-not-allowed disabled:opacity-40"
      >
        Shuffle
      </button>
    </div>
  );
}
