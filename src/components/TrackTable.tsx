import { useLayoutEffect, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { formatDuration, type Track } from "../lib/api";
import { usePlayback } from "../lib/playback";
import { useScroller } from "../lib/scroll";
import CoverArt from "./CoverArt";
import { useDisplayTitle, useSettings } from "../lib/settings";
import { beginDrag, isOverSelection, isOverText } from "../lib/textDrag";
import ArtistNames from "./ArtistNames";
import { AlbumLink, NavLink } from "./EntityLink";
import InflatePlaysDialog from "./InflatePlaysDialog";
import TrackContextMenu from "./TrackContextMenu";

const ROW = 56;
/** Height of the sticky top bar the column header sits under. */
const TOPBAR = 64;

interface Props {
  tracks: Track[];
  /** Unique row keys; needed when a track can appear twice (playlists). Defaults to track ids. */
  keys?: (string | number)[];
  showArtist?: boolean;
  showAlbum?: boolean;
  /** Playlist mode: unix-seconds the track was added, per row; adds an "Added" column. */
  addedAt?: number[];
  /** Playlist mode: shows "Remove from this playlist" in the menu. */
  onRemove?: (index: number) => void;
  /** Playlist mode: enables drag-to-reorder. */
  onReorder?: (from: number, to: number) => void;
}

/** "Added in the last 30 days"-style text for a unix-seconds timestamp. */
function addedLabel(secs: number): string {
  const days = (Date.now() / 1000 - secs) / 86400;
  if (days < 1) return "Added today";
  if (days < 7) return "Added in the last 7 days";
  if (days < 30) return "Added in the last 30 days";
  if (days < 90) return "Added in the last 3 months";
  if (days < 365) return "Added in the last year";
  return `Added ${new Date(secs * 1000).getFullYear()}`;
}

/**
 * Virtualized track list used by every page. It scrolls against the main viewport
 * (see ScrollContext) so pages can put headers above it.
 */
export default function TrackTable({
  tracks,
  keys,
  showArtist = true,
  showAlbum = true,
  addedAt,
  onRemove,
  onReorder,
}: Props) {
  const pb = usePlayback();
  const displayTitle = useDisplayTitle();
  const { dragText } = useSettings().settings;
  const scroller = useScroller();
  const playingId = pb.state.track?.id ?? null;
  const isPlaying = pb.state.status === "playing";

  const listRef = useRef<HTMLDivElement>(null);
  const [margin, setMargin] = useState(0);
  const [menu, setMenu] = useState<{ index: number; x: number; y: number } | null>(null);
  const [inflating, setInflating] = useState<Track | null>(null);
  const [drag, setDrag] = useState<{ from: number; over: number } | null>(null);

  // Offset of the list from the top of the scrolled content (headers above it can change size).
  useLayoutEffect(() => {
    if (!scroller || !listRef.current) return;
    const m =
      listRef.current.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
    setMargin((prev) => (Math.abs(prev - m) > 0.5 ? m : prev));
  });

  const virtualizer = useVirtualizer({
    count: tracks.length,
    getScrollElement: () => scroller,
    estimateSize: () => ROW,
    overscan: 10,
    scrollMargin: margin,
  });

  const cols = [
    "3rem",
    "minmax(0,3fr)",
    showArtist ? "minmax(0,2fr)" : null,
    showAlbum ? "minmax(0,2fr)" : null,
    addedAt ? "11rem" : null,
    "4rem",
    "7rem",
  ]
    .filter(Boolean)
    .join(" ");
  const gridStyle = { gridTemplateColumns: cols };

  const play = (index: number) => pb.playContext(tracks, index);
  const startReorder = (press: { clientX: number; clientY: number }, from: number, label: string) => {
    const rowAt = (under: Element | null) => {
      const row = under?.closest<HTMLElement>("[data-row-index]");
      return row && listRef.current?.contains(row) ? Number(row.dataset.rowIndex) : null;
    };
    beginDrag(press, label, {
      scroller,
      noSymbol: dragText,
      move: (under) => {
        const over = rowAt(under);
        setDrag({ from, over: over ?? from });
        return over !== null;
      },
      drop: (under) => {
        const to = rowAt(under);
        if (to !== null && to !== from) onReorder?.(from, to);
      },
      end: () => setDrag(null),
    });
  };
  const menuTrack = menu ? tracks[menu.index] : undefined;

  return (
    <div>
      <div
        style={{ ...gridStyle, top: TOPBAR }}
        className="sticky z-10 grid gap-4 border-b border-neutral-800 bg-neutral-900 px-4 pb-2 pt-2 text-xs uppercase tracking-wider text-neutral-400"
      >
        <span className="text-right">#</span>
        <span>Title</span>
        {showArtist && <span>Artist</span>}
        {showAlbum && <span>Album</span>}
        {addedAt && <span>Added</span>}
        <span className="text-right">Time</span>
        <span />
      </div>

      <div ref={listRef} style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
        {virtualizer.getVirtualItems().map((v) => {
          const t = tracks[v.index];
          const current = t.id === playingId;
          const dragLabel = `${displayTitle(t.title)} • ${t.artists.join(", ")}`;
          // Drop indicator: a line on the side the dragged row will land on.
          const dropMarker =
            drag && drag.over === v.index && drag.from !== v.index
              ? drag.from < v.index
                ? "border-b-2 border-green-500"
                : "border-t-2 border-green-500"
              : "";
          return (
            <div
              key={keys?.[v.index] ?? t.id}
              style={{
                ...gridStyle,
                position: "absolute",
                top: 0,
                left: 0,
                width: "100%",
                height: ROW,
                transform: `translateY(${v.start - virtualizer.options.scrollMargin}px)`,
              }}
              data-row-index={v.index}
              data-drag-label={dragLabel}
              onPointerDown={(e) => {
                if (!onReorder || e.button !== 0) return;
                // With normal selection, a press on text selects it; elsewhere reorders.
                if (!dragText) {
                  const { clientX: x, clientY: y } = e;
                  if (isOverText(e.target as Element, x, y) || isOverSelection(x, y)) return;
                  e.preventDefault();
                  window.getSelection()?.removeAllRanges();
                }
                startReorder(e, v.index, dragLabel);
              }}
              onDoubleClick={() => play(v.index)}
              onContextMenu={(e) => {
                // Right-clicking selected text gets the system menu (Copy).
                if (!dragText && window.getSelection()?.isCollapsed === false) return;
                e.preventDefault();
                setMenu({ index: v.index, x: e.clientX, y: e.clientY });
              }}
              className={`group grid items-center gap-4 rounded-md px-4 text-sm text-neutral-300 transition-colors hover:bg-white/10 ${dropMarker}`}
            >
              <div className="flex justify-end">
                {current && isPlaying ? (
                  <span className="text-green-500 group-hover:hidden">♪</span>
                ) : (
                  <span className={`group-hover:hidden ${current ? "text-green-500" : "text-neutral-500"}`}>
                    {v.index + 1}
                  </span>
                )}
                <button
                  onClick={() => (current ? pb.togglePlay() : play(v.index))}
                  aria-label={current && isPlaying ? "Pause" : `Play ${t.title}`}
                  className="hidden text-white group-hover:block"
                >
                  <svg viewBox="0 0 24 24" className="h-4 w-4 fill-current">
                    {current && isPlaying ? <path d="M6 5h4v14H6zm8 0h4v14h-4z" /> : <path d="M8 5v14l11-7z" />}
                  </svg>
                </button>
              </div>
              <div className="flex min-w-0 items-center gap-3">
                <CoverArt path={t.artPath} />
                <NavLink
                  to={{ name: "song", id: t.id }}
                  dragLabel={dragLabel}
                  className={`font-medium ${current ? "text-green-500" : "text-white"}`}
                >
                  {displayTitle(t.title)}
                </NavLink>
              </div>
              {showArtist && (
                <div className="flex min-w-0">
                  <ArtistNames artists={t.artists} />
                </div>
              )}
              {showAlbum && (
                <div className="flex min-w-0">
                  <AlbumLink album={t.album} artist={t.albumArtist} />
                </div>
              )}
              {addedAt && (
                <span className="truncate text-neutral-400" title={new Date(addedAt[v.index] * 1000).toLocaleString()}>
                  {addedLabel(addedAt[v.index])}
                </span>
              )}
              <span className="text-right tabular-nums text-neutral-400">{formatDuration(t.durationMs)}</span>
              <div className="invisible flex justify-end gap-1 text-xs group-hover:visible">
                <button
                  onClick={() => pb.playNext(t)}
                  title="Play next"
                  className="rounded px-1.5 py-0.5 text-neutral-400 hover:bg-white/10 hover:text-white"
                >
                  Next
                </button>
                <button
                  onClick={() => pb.addToQueue(t)}
                  title="Add to queue"
                  className="rounded px-1.5 py-0.5 text-neutral-400 hover:bg-white/10 hover:text-white"
                >
                  +Q
                </button>
                <button
                  onClick={(e) => {
                    const r = e.currentTarget.getBoundingClientRect();
                    setMenu({ index: v.index, x: r.left, y: r.bottom });
                  }}
                  aria-label="More options"
                  className="rounded px-1.5 py-0.5 text-neutral-400 hover:bg-white/10 hover:text-white"
                >
                  ⋯
                </button>
              </div>
            </div>
          );
        })}
      </div>

      {menu && menuTrack && (
        <TrackContextMenu
          track={menuTrack}
          x={menu.x}
          y={menu.y}
          onClose={() => setMenu(null)}
          onRemove={onRemove ? () => onRemove(menu.index) : undefined}
          onInflate={() => setInflating(menuTrack)}
        />
      )}
      {inflating && <InflatePlaysDialog track={inflating} onClose={() => setInflating(null)} />}
    </div>
  );
}
