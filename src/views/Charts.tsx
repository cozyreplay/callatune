import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { formatTotalDuration, getCharts, type ChartRange } from "../lib/api";
import { useNav } from "../lib/nav";
import { usePlayback } from "../lib/playback";
import { CertBadge } from "../lib/certifications";
import { useDisplayTitle, useSettings } from "../lib/settings";
import { useLoad } from "../lib/useLoad";
import AlbumCard, { CARD_GRID } from "../components/AlbumCard";
import ArtistCard from "../components/ArtistCard";
import ArtistNames from "../components/ArtistNames";
import CoverArt from "../components/CoverArt";

const RANGES: { id: ChartRange; label: string }[] = [
  { id: "week", label: "Last 7 days" },
  { id: "month", label: "Last 30 days" },
  { id: "year", label: "Last year" },
  { id: "all", label: "All time" },
];
const INITIAL = 10;
const MAX = 50;

const plays = (n: number) => `${n} play${n === 1 ? "" : "s"}`;

export default function Charts() {
  const { settings, update } = useSettings();
  const range = settings.chartRange;
  const [expanded, setExpanded] = useState(false);
  const [version, setVersion] = useState(0);
  const pb = usePlayback();
  const { navigate } = useNav();
  const displayTitle = useDisplayTitle();
  const limit = expanded ? MAX : INITIAL;

  // A new listen was logged in the backend.
  useEffect(() => {
    const bump = () => setVersion((v) => v + 1);
    const offs = [listen("charts://changed", bump), listen("library-updated", bump)];
    return () => offs.forEach((o) => void o.then((off) => off()));
  }, []);

  const { data, error } = useLoad(() => getCharts(range, limit), [range, limit, version]);

  const tabs = (
    <div className="flex flex-wrap gap-2">
      {RANGES.map((r) => (
        <button
          key={r.id}
          onClick={() => void update("chartRange", r.id).catch(() => {})}
          className={`rounded-full px-4 py-1.5 text-sm font-bold transition-colors ${
            r.id === range ? "bg-white text-black" : "bg-neutral-800 text-white hover:bg-neutral-700"
          }`}
        >
          {r.label}
        </button>
      ))}
    </div>
  );

  let body;
  if (error) {
    body = <p className="text-red-400">Couldn’t load charts: {error}</p>;
  } else if (!data) {
    body = null;
  } else if (data.summary.plays === 0) {
    body = (
      <div className="flex min-h-64 flex-col items-center justify-center gap-2 text-center">
        <h3 className="text-xl font-bold">Nothing here yet</h3>
        <p className="max-w-sm text-neutral-400">
          {range === "all"
            ? "Songs you listen to will be ranked here. A play counts once you’ve heard a good part of it."
            : "No listening in this period. Try a longer range, or play some music."}
        </p>
      </div>
    );
  } else {
    const { summary, tracks, artists, albums } = data;
    const queue = tracks.map((t) => t.track);
    const canExpand = !expanded && (tracks.length >= INITIAL || artists.length >= INITIAL || albums.length >= INITIAL);
    body = (
      <div className="flex flex-col gap-8">
        <p className="text-sm text-neutral-400">
          {plays(summary.plays)} • {formatTotalDuration(summary.listenedMs)} listened • {summary.distinctTracks} different
          song{summary.distinctTracks === 1 ? "" : "s"}
        </p>

        <section>
          <h3 className="mb-2 text-2xl font-bold">Top Songs</h3>
          <ol className="flex flex-col">
            {tracks.map((c, i) => {
              const current = pb.state.track?.id === c.track.id;
              return (
                <li
                  key={c.track.id}
                  data-drag-label={`${displayTitle(c.track.title)} • ${c.track.artists.join(", ")}`}
                  onDoubleClick={() => pb.playContext(queue, i)}
                  className="group grid cursor-default grid-cols-[2.5rem_minmax(0,1fr)_auto] items-center gap-3 rounded-md px-2 py-2 hover:bg-neutral-800/70"
                >
                  <button
                    onClick={() => pb.playContext(queue, i)}
                    title="Play"
                    className="text-center text-neutral-400 group-hover:text-white"
                  >
                    <span className={current ? "text-green-500" : ""}>{i + 1}</span>
                  </button>
                  <div className="flex min-w-0 items-center gap-3">
                    <CoverArt path={c.track.artPath} className="h-10 w-10" />
                    <div className="min-w-0">
                      <button
                        onClick={() => navigate({ name: "song", id: c.track.id })}
                        className={`block max-w-full truncate text-left text-sm font-bold hover:underline ${
                          current ? "text-green-500" : "text-white"
                        }`}
                      >
                        {displayTitle(c.track.title)}
                      </button>
                      <div className="truncate text-xs text-neutral-400">
                        <ArtistNames artists={c.track.artists} />
                      </div>
                    </div>
                  </div>
                  <div className="flex items-center gap-3">
                    <CertBadge kind="song" plays={c.totalPlays} />
                    <span className="text-sm tabular-nums text-neutral-400">{plays(c.plays)}</span>
                  </div>
                </li>
              );
            })}
          </ol>
        </section>

        <section>
          <h3 className="mb-3 text-2xl font-bold">Top Artists</h3>
          <div className={CARD_GRID}>
            {artists.map((c, i) => (
              <ArtistCard key={c.artist.name} artist={c.artist} detail={`#${i + 1} • ${plays(c.plays)}`} />
            ))}
          </div>
        </section>

        <section>
          <h3 className="mb-3 text-2xl font-bold">Top Albums</h3>
          <div className={CARD_GRID}>
            {albums.map((c, i) => (
              <AlbumCard
                key={`${c.album.album}\u0000${c.album.artist}`}
                album={c.album}
                detail={`#${i + 1} • ${plays(c.plays)}`}
                totalPlays={c.totalPlays}
              />
            ))}
          </div>
        </section>

        {canExpand && (
          <button
            onClick={() => setExpanded(true)}
            className="self-center rounded-full border border-neutral-500 px-5 py-2 text-sm font-bold hover:border-white"
          >
            Show more
          </button>
        )}
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-6 px-6 pb-8 pt-2">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="text-3xl font-bold">Your Charts</h2>
        {tabs}
      </div>
      {body}
    </div>
  );
}
