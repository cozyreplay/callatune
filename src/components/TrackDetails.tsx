import {
  formatChannels,
  formatFileSize,
  formatSampleRate,
  formatTotalDuration,
  type FileInfo,
  type Track,
  type TrackStats,
} from "../lib/api";

const fileFormat = (path: string) => path.split(".").pop()?.toUpperCase() ?? "";
const dash = (v: string | null | undefined) => v || "—";

function formatPlayed(epochSeconds: number | null): string {
  if (epochSeconds === null) return "Never";
  return new Date(epochSeconds * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

/** `compact` narrows the label column for side panels. */
const grid = (compact?: boolean) =>
  `grid gap-x-6 gap-y-2 text-sm ${
    compact ? "grid-cols-[6.5rem_minmax(0,1fr)] gap-x-3" : "max-w-3xl grid-cols-[10rem_minmax(0,1fr)]"
  }`;

/** Plays, last played, listening time and track number. */
export function TrackSummaryDetails({
  track,
  stats,
  compact,
}: {
  track: Track;
  stats: TrackStats;
  compact?: boolean;
}) {
  return (
    <dl className={grid(compact)}>
      <Row label="Plays" value={String(stats.playCount)} />
      <Row label="Last played" value={formatPlayed(stats.lastPlayedAt)} />
      <Row
        label="Total listening time"
        value={stats.totalListenedMs > 0 ? formatTotalDuration(stats.totalListenedMs) : "—"}
      />
      <Row label="Track number" value={track.trackNo ? String(track.trackNo) : "—"} />
    </dl>
  );
}

/** Technical details of the track's file. */
export function FileDetails({ track, info, compact }: { track: Track; info: FileInfo | null; compact?: boolean }) {
  const scanned = info?.codec != null;
  return (
    <div className={compact ? "mt-3" : "mt-3 max-w-3xl"}>
      <dl className={grid(compact)}>
        <Row label="Quality" value={dash(info?.quality)} />
        <Row label="Format" value={dash(info?.codec ?? fileFormat(track.path))} />
        <Row label="Bit depth" value={info?.bitDepth ? `${info.bitDepth}-bit` : "—"} />
        <Row label="Sample rate" value={info?.sampleRate ? formatSampleRate(info.sampleRate) : "—"} />
        <Row label="Bitrate" value={info?.bitrate ? `${info.bitrate} kbps` : "—"} />
        <Row label="Channels" value={info?.channels ? formatChannels(info.channels) : "—"} />
        <Row label="File size" value={info?.fileSize ? formatFileSize(info.fileSize) : "—"} />
        <Row label="File" value={track.path} breakAll />
      </dl>
      {!scanned && (
        <p className="mt-3 text-xs text-neutral-500">
          Detailed file info is read during a scan. Rescan this song's folder to fill it in.
        </p>
      )}
    </div>
  );
}

function Row({ label, value, breakAll }: { label: string; value: string; breakAll?: boolean }) {
  return (
    <>
      <dt className="text-neutral-400">{label}</dt>
      <dd className={`text-white ${breakAll ? "break-all" : ""}`}>{value}</dd>
    </>
  );
}
