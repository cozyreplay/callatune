import { useEffect, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { getListeningStats, type ListeningStats } from "../lib/api";
import { useNav } from "../lib/nav";
import { usePlayback } from "../lib/playback";
import { useDisplayTitle } from "../lib/settings";
import { useLoad } from "../lib/useLoad";
import ArtistCard from "../components/ArtistCard";
import ArtistNames from "../components/ArtistNames";
import { CARD_GRID } from "../components/AlbumCard";
import CoverArt from "../components/CoverArt";

const WEEKS = 4;

const count = (n: number, word: string) => `${n.toLocaleString()} ${word}${n === 1 ? "" : "s"}`;
const minutes = (ms: number) => Math.round(ms / 60000);
const date = (d: Date, opts: Intl.DateTimeFormatOptions) => d.toLocaleDateString(undefined, opts);
const hourLabel = (h: number) => new Date(2000, 0, 1, h).toLocaleTimeString(undefined, { hour: "numeric" });

/** The 7 days ending `ago` weeks before today, delimited by local midnights. */
function weekWindow(ago: number) {
  const now = new Date();
  const midnight = (offset: number) => new Date(now.getFullYear(), now.getMonth(), now.getDate() + offset);
  const first = -7 * ago - 6;
  const edges = Array.from({ length: 8 }, (_, i) => midnight(first + i));
  const short: Intl.DateTimeFormatOptions = { month: "short", day: "numeric" };
  return {
    days: edges.slice(0, 7),
    bounds: edges.map((d) => d.getTime() / 1000),
    prevStart: midnight(first - 7).getTime() / 1000,
    label: ago === 0 ? "Last 7 days" : `${date(edges[0], short)} – ${date(edges[6], short)}`,
  };
}

export default function Stats() {
  const [ago, setAgo] = useState(0);
  const [version, setVersion] = useState(0);
  const week = weekWindow(ago);

  // A new listen was logged in the backend.
  useEffect(() => {
    const bump = () => setVersion((v) => v + 1);
    const offs = [listen("charts://changed", bump), listen("library-updated", bump)];
    return () => offs.forEach((o) => void o.then((off) => off()));
  }, []);

  // Keep the week with its numbers, so labels never describe the previously selected one.
  const { data, error } = useLoad(
    async () => ({ week, stats: await getListeningStats(week.bounds, week.prevStart) }),
    [week.bounds[0], version],
  );

  let body: ReactNode = null;
  if (error) {
    body = <p className="text-red-400">Couldn’t load your stats: {error}</p>;
  } else if (data && !data.stats.hasHistory) {
    body = (
      <Empty title="No stats yet">
        Play some music and your weekly listening recap will show up here. A play counts once you’ve heard a good part
        of it.
      </Empty>
    );
  } else if (data && data.stats.totals.plays === 0) {
    body = <Empty title="A quiet week">Nothing was played in this period. Pick another week, or put something on.</Empty>;
  } else if (data) {
    body = <Recap stats={data.stats} days={data.week.days} />;
  }

  return (
    <div className="flex flex-col gap-6 px-6 pb-8 pt-2">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="text-3xl font-bold">Listening Stats</h2>
        <div className="flex flex-wrap gap-2">
          {Array.from({ length: WEEKS }, (_, i) => (
            <button
              key={i}
              onClick={() => setAgo(i)}
              aria-pressed={i === ago}
              className={`rounded-full px-4 py-1.5 text-sm font-bold transition-colors ${
                i === ago ? "bg-white text-black" : "bg-neutral-800 text-white hover:bg-neutral-700"
              }`}
            >
              {weekWindow(i).label}
            </button>
          ))}
        </div>
      </div>
      {body}
    </div>
  );
}

function Empty({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="flex min-h-64 flex-col items-center justify-center gap-2 text-center">
      <h3 className="text-xl font-bold">{title}</h3>
      <p className="max-w-sm text-neutral-400">{children}</p>
    </div>
  );
}

function comparison(now: number, before: number): string {
  if (before === 0) return "Nothing played the week before to compare with.";
  const diff = minutes(now) - minutes(before);
  if (diff === 0) return "About the same as the week before.";
  return `${diff > 0 ? "▲" : "▼"} ${count(Math.abs(diff), "minute")} ${diff > 0 ? "more" : "less"} than the week before.`;
}

function Recap({ stats, days }: { stats: ListeningStats; days: Date[] }) {
  const pb = usePlayback();
  const { navigate } = useNav();
  const displayTitle = useDisplayTitle();
  const { totals, previous, topArtists, topTracks, onRepeat } = stats;
  const queue = topTracks.map((t) => t.track);
  const artist = topArtists[0];
  const song = topTracks[0];
  const bestDay = stats.days.indexOf(Math.max(...stats.days));
  const peakHour = stats.hours.indexOf(Math.max(...stats.hours));
  const compare = previous.plays > 0;

  return (
    <div className="flex flex-col gap-8">
      <section className="rounded-xl bg-neutral-900/70 p-5">
        <p className="text-sm font-bold text-neutral-400">Time listened</p>
        <p className="text-5xl font-extrabold">{count(minutes(totals.listenedMs), "minute")}</p>
        <p className="mt-1 text-sm text-neutral-300">{comparison(totals.listenedMs, previous.listenedMs)}</p>
        <p className="mt-1 text-sm text-neutral-400">
          {count(totals.plays, "play")} • {count(totals.distinctTracks, "song")} •{" "}
          {count(totals.distinctArtists, "artist")}
        </p>
        <Bars
          className="mt-5 h-40"
          values={stats.days}
          axis={days.map((d) => date(d, { weekday: "short" }))}
          titles={days.map((d) => date(d, { weekday: "long", month: "short", day: "numeric" }))}
        />
      </section>

      <section>
        <h3 className="mb-3 text-2xl font-bold">Highlights</h3>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(15rem,1fr))] gap-3">
          {artist && (
            <Highlight
              label="Top artist"
              art={<CoverArt path={artist.artist.artPath} className="h-16 w-16 !rounded-full" />}
              value={artist.artist.name}
              detail={`${count(minutes(artist.listenedMs), "minute")} • ${count(artist.plays, "play")}`}
              onClick={() => navigate({ name: "artist", artist: artist.artist.name })}
            />
          )}
          {song && (
            <Highlight
              label="Top song"
              art={<CoverArt path={song.track.artPath} className="h-16 w-16" />}
              value={displayTitle(song.track.title)}
              detail={`${song.track.artists.join(", ")} • ${count(song.plays, "play")}`}
              onClick={() => navigate({ name: "song", id: song.track.id })}
            />
          )}
          {onRepeat && (
            <Highlight
              label="On repeat"
              art={<CoverArt path={onRepeat.track.artPath} className="h-16 w-16" />}
              value={displayTitle(onRepeat.track.title)}
              detail={`${count(onRepeat.plays, "play")} on ${date(new Date(onRepeat.playedAt * 1000), { weekday: "long" })}`}
              onClick={() => navigate({ name: "song", id: onRepeat.track.id })}
            />
          )}
          <Highlight
            label="Biggest day"
            value={date(days[bestDay], { weekday: "long" })}
            detail={`${count(minutes(stats.days[bestDay]), "minute")} listened`}
          />
          <Highlight
            label="New to you"
            value={count(stats.newArtistCount, "new artist")}
            detail={`${count(stats.newTrackCount, "song")} played for the first time`}
          />
          <Highlight
            label="Current streak"
            value={count(stats.streakDays, "day")}
            detail={stats.streakDays > 0 ? "In a row with music" : "Play something to start one"}
          />
        </div>
      </section>

      <div className="grid gap-8 xl:grid-cols-2">
        <section className="min-w-0">
          <h3 className="mb-2 text-2xl font-bold">Top artists</h3>
          <ol>
            {topArtists.map((a, i) => (
              <li key={a.artist.name}>
                <button
                  data-drag-label={a.artist.name}
                  onClick={() => navigate({ name: "artist", artist: a.artist.name })}
                  className="grid w-full grid-cols-[1.5rem_2.5rem_minmax(0,1fr)_auto] items-center gap-3 rounded-md px-2 py-2 text-left hover:bg-neutral-800/70"
                >
                  <span className="text-center text-neutral-400">{i + 1}</span>
                  {compare ? <Movement rank={i + 1} prev={a.prevRank} /> : <span />}
                  <span className="flex min-w-0 items-center gap-3">
                    <CoverArt path={a.artist.artPath} className="h-10 w-10 !rounded-full" />
                    <span className="truncate text-sm font-bold">{a.artist.name}</span>
                  </span>
                  <span className="text-sm tabular-nums text-neutral-400">{minutes(a.listenedMs)} min</span>
                </button>
              </li>
            ))}
          </ol>
        </section>

        <section className="min-w-0">
          <h3 className="mb-2 text-2xl font-bold">Top songs</h3>
          <ol>
            {topTracks.map((t, i) => {
              const current = pb.state.track?.id === t.track.id;
              return (
                <li
                  key={t.track.id}
                  data-drag-label={`${displayTitle(t.track.title)} • ${t.track.artists.join(", ")}`}
                  onDoubleClick={() => pb.playContext(queue, i)}
                  className="group grid cursor-default grid-cols-[1.5rem_2.5rem_minmax(0,1fr)_auto] items-center gap-3 rounded-md px-2 py-2 hover:bg-neutral-800/70"
                >
                  <button
                    onClick={() => pb.playContext(queue, i)}
                    title="Play"
                    className={`text-center ${current ? "text-green-500" : "text-neutral-400 group-hover:text-white"}`}
                  >
                    <span className="group-hover:hidden">{i + 1}</span>
                    <svg viewBox="0 0 24 24" className="mx-auto hidden h-4 w-4 fill-current group-hover:block">
                      <path d="M8 5v14l11-7z" />
                    </svg>
                  </button>
                  {compare ? <Movement rank={i + 1} prev={t.prevRank} /> : <span />}
                  <div className="flex min-w-0 items-center gap-3">
                    <CoverArt path={t.track.artPath} className="h-10 w-10" />
                    <div className="min-w-0">
                      <button
                        onClick={() => navigate({ name: "song", id: t.track.id })}
                        className={`block max-w-full truncate text-left text-sm font-bold hover:underline ${
                          current ? "text-green-500" : "text-white"
                        }`}
                      >
                        {displayTitle(t.track.title)}
                      </button>
                      <div className="truncate text-xs text-neutral-400">
                        <ArtistNames artists={t.track.artists} />
                      </div>
                    </div>
                  </div>
                  <span className="text-sm tabular-nums text-neutral-400">{count(t.plays, "play")}</span>
                </li>
              );
            })}
          </ol>
        </section>
      </div>

      <section className="rounded-xl bg-neutral-900/70 p-5">
        <h3 className="text-2xl font-bold">When you listen</h3>
        <p className="mt-1 text-sm text-neutral-400">Most of it around {hourLabel(peakHour)}.</p>
        <Bars
          className="mt-4 h-28"
          values={stats.hours}
          axis={stats.hours.map((_, h) => (h % 6 === 0 ? hourLabel(h) : ""))}
          titles={stats.hours.map((_, h) => `${hourLabel(h)} – ${hourLabel((h + 1) % 24)}`)}
        />
      </section>

      {stats.newArtists.length > 0 && (
        <section>
          <h3 className="mb-3 text-2xl font-bold">Discovered this week</h3>
          <div className={CARD_GRID}>
            {stats.newArtists.map((a) => (
              <ArtistCard key={a.name} artist={a} />
            ))}
          </div>
        </section>
      )}
    </div>
  );
}

function Highlight(props: { label: string; value: string; detail: string; art?: ReactNode; onClick?: () => void }) {
  const inner = (
    <>
      {props.art}
      <span className="min-w-0">
        <span className="block text-xs font-bold uppercase tracking-wide text-green-500">{props.label}</span>
        <span className="block truncate text-xl font-bold">{props.value}</span>
        <span className="block truncate text-sm text-neutral-400">{props.detail}</span>
      </span>
    </>
  );
  const box = "flex min-h-24 min-w-0 items-center gap-4 rounded-xl bg-neutral-900/70 p-4 text-left";
  return props.onClick ? (
    <button onClick={props.onClick} className={`${box} transition-colors hover:bg-neutral-800`}>
      {inner}
    </button>
  ) : (
    <div className={box}>{inner}</div>
  );
}

/** Change in chart position since the week before. */
function Movement({ rank, prev }: { rank: number; prev: number | null }) {
  if (prev === null) return <span className="text-center text-[10px] font-bold text-sky-400">NEW</span>;
  const up = prev - rank;
  const title = up === 0 ? "Same position as the week before" : `Was #${prev} the week before`;
  return (
    <span
      title={title}
      aria-label={title}
      className={`text-center text-xs tabular-nums ${up > 0 ? "text-green-500" : up < 0 ? "text-red-400" : "text-neutral-500"}`}
    >
      {up === 0 ? "–" : `${up > 0 ? "▲" : "▼"}${Math.abs(up)}`}
    </span>
  );
}

/** Single-series column chart of listening time; hovering or focusing a column shows its value. */
function Bars({ values, axis, titles, className }: { values: number[]; axis: string[]; titles: string[]; className: string }) {
  const [active, setActive] = useState<number | null>(null);
  const max = Math.max(...values, 1);
  const describe = (i: number) => {
    const ms = values[i];
    return `${titles[i]}: ${ms > 0 && ms < 60000 ? "under 1 minute" : count(minutes(ms), "minute")}`;
  };
  return (
    <div>
      <p className="h-5 text-xs text-neutral-300">{active === null ? "" : describe(active)}</p>
      <div className={`flex items-stretch gap-0.5 border-b border-neutral-700 ${className}`} onMouseLeave={() => setActive(null)}>
        {values.map((v, i) => (
          // The whole column is the hover target, not just the bar.
          <div
            key={i}
            tabIndex={0}
            role="img"
            aria-label={describe(i)}
            onMouseEnter={() => setActive(i)}
            onFocus={() => setActive(i)}
            onBlur={() => setActive(null)}
            className="flex flex-1 items-end justify-center outline-none"
          >
            <div
              className={`w-full max-w-10 rounded-t ${active === i ? "bg-green-400" : "bg-green-600"}`}
              style={{ height: v > 0 ? `max(2px, ${(v / max) * 100}%)` : 0 }}
            />
          </div>
        ))}
      </div>
      <div className="mt-1 flex gap-0.5 text-xs text-neutral-500">
        {axis.map((label, i) => (
          <span key={i} className="min-w-0 flex-1 whitespace-nowrap text-center">
            {label}
          </span>
        ))}
      </div>
    </div>
  );
}
