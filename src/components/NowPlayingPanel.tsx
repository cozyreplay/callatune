import { useEffect, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import CoverArt from "./CoverArt";
import ArtistNames from "./ArtistNames";
import { ArtistLink, NavLink } from "./EntityLink";
import { FileDetails, TrackSummaryDetails } from "./TrackDetails";
import {
  artUrl,
  formatDuration,
  getArtistDetail,
  getCharts,
  getListeningStats,
  getLyrics,
  getTrackFileInfo,
  getTrackStats,
  type ArtistSummary,
  type Track,
} from "../lib/api";
import { useNav } from "../lib/nav";
import { usePlayback } from "../lib/playback";
import { useDisplayTitle, useSettings } from "../lib/settings";
import { useLoad } from "../lib/useLoad";

const PICKS = 2;
const PREVIEW_LINES = 4;
/** How deep in the all-time chart we look for the artist. */
const CHART_DEPTH = 50;

const count = (n: number, word: string) => `${n.toLocaleString()} ${word}${n === 1 ? "" : "s"}`;

function pickRandom<T>(items: T[], n: number): T[] {
  const copy = [...items];
  for (let i = copy.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [copy[i], copy[j]] = [copy[j], copy[i]];
  }
  return copy.slice(0, n);
}

/** The last 7 days as the stats page asks for them (8 local midnights). */
function thisWeek() {
  const now = new Date();
  const midnight = (offset: number) => new Date(now.getFullYear(), now.getMonth(), now.getDate() + offset);
  return {
    bounds: Array.from({ length: 8 }, (_, i) => midnight(-6 + i).getTime() / 1000),
    prevStart: midnight(-13).getTime() / 1000,
  };
}

interface ArtistInfo {
  name: string;
  summary: ArtistSummary;
  picks: Track[];
  chartRank: number | null;
  chartPlays: number;
  weekRank: number | null;
  weekPlays: number;
}

/** Right-hand "now playing" panel: cover, credits, lyrics preview, more from the artists and details. */
export default function NowPlayingPanel({ onClose }: { onClose: () => void }) {
  const { track } = usePlayback().state;
  return (
    <aside className="flex w-80 shrink-0 flex-col overflow-hidden rounded-lg bg-neutral-900">
      <div className="flex items-center justify-between px-4 pb-2 pt-4">
        <h2 className="text-lg font-bold">Now playing</h2>
        <button onClick={onClose} aria-label="Close now playing" className="text-neutral-400 hover:text-white">
          ✕
        </button>
      </div>
      {/* Keyed so each song starts from the top with fresh random picks. */}
      {track && <PanelBody key={track.id} track={track} />}
    </aside>
  );
}

function PanelBody({ track }: { track: Track }) {
  const displayTitle = useDisplayTitle();
  const [showAll, setShowAll] = useState(false);
  const [version, setVersion] = useState(0);

  // A listen was logged: chart positions may have moved.
  useEffect(() => {
    const bump = () => setVersion((v) => v + 1);
    const off = listen("charts://changed", bump);
    return () => void off.then((f) => f());
  }, []);

  // Picked once per song so a chart update can't re-roll them mid-song.
  const loaded = useLoad(async () => {
    const found = await Promise.all(track.artists.map((name) => getArtistDetail(name).catch(() => null)));
    return track.artists.flatMap((name, i) => {
      const detail = found[i];
      if (!detail) return [];
      const picks = pickRandom(
        detail.allTracks.filter((t) => t.id !== track.id),
        PICKS,
      );
      return [{ name, summary: detail.summary, picks }];
    });
  }, [track.id]);

  const ranks = useLoad(async () => {
    const week = thisWeek();
    const [charts, stats] = await Promise.all([
      getCharts("all", CHART_DEPTH).catch(() => null),
      getListeningStats(week.bounds, week.prevStart).catch(() => null),
    ]);
    return { chart: charts?.artists ?? [], week: stats?.topArtists ?? [] };
  }, [track.id, version]);

  const infos: ArtistInfo[] = (loaded.data ?? []).map((a) => {
    const chartIdx = ranks.data?.chart.findIndex((c) => c.artist.name === a.name) ?? -1;
    const weekIdx = ranks.data?.week.findIndex((w) => w.artist.name === a.name) ?? -1;
    return {
      ...a,
      chartRank: chartIdx >= 0 ? chartIdx + 1 : null,
      chartPlays: chartIdx >= 0 ? ranks.data!.chart[chartIdx].plays : 0,
      weekRank: weekIdx >= 0 ? weekIdx + 1 : null,
      weekPlays: weekIdx >= 0 ? ranks.data!.week[weekIdx].plays : 0,
    };
  });

  const details = useLoad(
    async () => {
      const [stats, fileInfo] = await Promise.all([getTrackStats(track.id), getTrackFileInfo(track.id)]);
      return { stats, fileInfo };
    },
    [track.id, version],
  );

  return (
    <div className="min-h-0 flex-1 space-y-6 overflow-y-auto px-4 pb-4">
      <div>
        <CoverArt path={track.artPath} className="aspect-square h-auto w-full shadow-xl" />
        <div className="mt-4 min-w-0">
          <div className="flex">
            <NavLink
              to={{ name: "song", id: track.id }}
              dragLabel={`${displayTitle(track.title)} • ${track.artists.join(", ")}`}
              className="text-2xl font-extrabold text-white"
            >
              {displayTitle(track.title)}
            </NavLink>
          </div>
          <div className="mt-1 flex text-sm text-neutral-300">
            <ArtistNames artists={track.artists} />
          </div>
          <div className="mt-0.5 flex text-sm text-neutral-400">
            <NavLink to={{ name: "album", album: track.album, artist: track.albumArtist }}>{track.album}</NavLink>
          </div>
        </div>
      </div>

      <LyricsPreview track={track} />

      {infos
        .filter((a) => a.picks.length > 0)
        .map((a) => (
          <Section key={a.name} title={`More from ${a.name}`}>
            <ul className="-mx-2">
              {a.picks.map((t) => (
                <PickRow key={t.id} track={t} />
              ))}
            </ul>
          </Section>
        ))}

      {infos.map((a) => (
        <AboutArtist key={a.name} info={a} />
      ))}

      <Section title="Details">
        {details.data ? (
          <>
            <TrackSummaryDetails track={track} stats={details.data.stats} compact />
            <button
              onClick={() => setShowAll((s) => !s)}
              aria-expanded={showAll}
              className="mt-3 text-sm font-bold text-neutral-300 hover:text-white hover:underline"
            >
              {showAll ? "Show less" : "Show All"}
            </button>
            {showAll && <FileDetails track={track} info={details.data.fileInfo} compact />}
          </>
        ) : (
          <p className="text-sm text-neutral-500">{details.error ?? "Loading…"}</p>
        )}
      </Section>
    </div>
  );
}

function Section({ title, children }: { title: ReactNode; children: ReactNode }) {
  return (
    <section>
      <h3 className="mb-2 truncate text-base font-bold">{title}</h3>
      {children}
    </section>
  );
}

/** A song from the same artist; double-click (or the play button) plays it. */
function PickRow({ track }: { track: Track }) {
  const pb = usePlayback();
  const displayTitle = useDisplayTitle();
  return (
    <li
      onDoubleClick={() => pb.playContext([track], 0)}
      data-drag-label={`${displayTitle(track.title)} • ${track.artists.join(", ")}`}
      className="group flex items-center gap-3 rounded-md px-2 py-1.5 hover:bg-white/10"
    >
      <div className="relative shrink-0">
        <CoverArt path={track.artPath} className="h-10 w-10" />
        <button
          onClick={() => pb.playContext([track], 0)}
          aria-label={`Play ${displayTitle(track.title)}`}
          className="absolute inset-0 hidden items-center justify-center rounded bg-black/60 group-hover:flex"
        >
          <svg viewBox="0 0 24 24" className="h-5 w-5 fill-white">
            <path d="M8 5v14l11-7z" />
          </svg>
        </button>
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex">
          <NavLink to={{ name: "song", id: track.id }} className="text-sm text-white">
            {displayTitle(track.title)}
          </NavLink>
        </div>
        <div className="flex text-xs text-neutral-400">
          <ArtistNames artists={track.artists} />
        </div>
      </div>
      <span className="shrink-0 text-xs tabular-nums text-neutral-500">{formatDuration(track.durationMs)}</span>
    </li>
  );
}

type PreviewState = { status: "loading" } | { status: "done"; lines: string[]; instrumental: boolean };

/** The first few lines of the song's lyrics; hovering reveals a button that opens the lyrics page. */
function LyricsPreview({ track }: { track: Track }) {
  const { navigate } = useNav();
  const [state, setState] = useState<PreviewState>({ status: "loading" });

  useEffect(() => {
    let cancelled = false;
    // Same short pause as the lyrics page so skipping songs doesn't fire a request each.
    const timer = window.setTimeout(() => {
      getLyrics(track.id).then(
        (lyrics) => {
          if (cancelled) return;
          const raw = lyrics?.synced?.map((l) => l.text) ?? lyrics?.plain?.split("\n") ?? [];
          const lines = raw.map((l) => l.trim()).filter(Boolean).slice(0, PREVIEW_LINES);
          setState({ status: "done", lines, instrumental: lyrics?.instrumental ?? false });
        },
        () => !cancelled && setState({ status: "done", lines: [], instrumental: false }),
      );
    }, 300);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [track.id]);

  let body: ReactNode;
  if (state.status === "loading") body = <p className="text-sm text-neutral-300">Looking for lyrics…</p>;
  else if (state.instrumental) body = <p className="text-sm font-semibold text-neutral-200">♪ Instrumental</p>;
  else if (state.lines.length === 0) body = <p className="text-sm text-neutral-300">No lyrics found.</p>;
  else
    body = (
      <p className="space-y-1 text-lg font-bold leading-snug">
        {state.lines.map((l, i) => (
          <span key={i} className="block">
            {l}
          </span>
        ))}
      </p>
    );

  return (
    <section className="group relative overflow-hidden rounded-lg bg-neutral-700/60 p-4">
      <h3 className="mb-2 text-sm font-bold text-neutral-200">Lyrics preview</h3>
      {body}
      <div className="absolute inset-0 hidden items-center justify-center bg-black/50 group-hover:flex group-focus-within:flex">
        <button
          onClick={() => navigate({ name: "lyrics" })}
          className="rounded-full bg-white px-4 py-2 text-sm font-bold text-black hover:scale-105"
        >
          See Lyrics
        </button>
      </div>
    </section>
  );
}

/** Banner (or the artist's picture), name, counts and where they sit in the charts and stats. */
function AboutArtist({ info }: { info: ArtistInfo }) {
  const { artistSameImage } = useSettings().settings;
  const { summary } = info;
  const src = artUrl(artistSameImage ? summary.artPath : summary.bannerPath);

  return (
    <Section title="About the artist">
      <div className="overflow-hidden rounded-lg bg-neutral-800">
        <div className="relative h-32 bg-gradient-to-br from-neutral-600 to-neutral-800">
          {src && <img src={src} alt="" draggable={false} className="absolute inset-0 h-full w-full object-cover" />}
          <div className="absolute inset-0 bg-gradient-to-t from-black/70 to-transparent" />
        </div>
        <div className="space-y-1 p-4">
          <div className="flex">
            <ArtistLink name={info.name} className="text-lg font-bold text-white" />
          </div>
          <p className="text-sm text-neutral-400">
            {count(summary.albumCount, "album")} • {count(summary.trackCount, "song")}
          </p>
          {info.chartRank !== null && (
            <p className="text-sm text-neutral-300">
              <span className="font-bold text-green-500">#{info.chartRank}</span> in your charts · all time (
              {count(info.chartPlays, "play")})
            </p>
          )}
          {info.weekRank !== null && (
            <p className="text-sm text-neutral-300">
              <span className="font-bold text-green-500">#{info.weekRank}</span> in your listening stats · last 7 days (
              {count(info.weekPlays, "play")})
            </p>
          )}
        </div>
      </div>
    </Section>
  );
}
