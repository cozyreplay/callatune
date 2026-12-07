import { useEffect, useState } from "react";
import {
  exportPlaylist,
  formatTotalDuration,
  getPlaylist,
  pickPlaylistSavePath,
  removeFromPlaylist,
  reorderPlaylist,
  type PlaylistEntry,
} from "../lib/api";
import { useNav } from "../lib/nav";
import { usePlaylists } from "../lib/playlists";
import { useLoad } from "../lib/useLoad";
import NotFound from "../components/NotFound";
import PageHeader, { Dot } from "../components/PageHeader";
import PlayActions from "../components/PlayActions";
import { PlaylistCover } from "../components/PlaylistCard";
import TrackTable from "../components/TrackTable";

export default function Playlist({ id }: { id: number }) {
  const pl = usePlaylists();
  const { navigate } = useNav();
  const { data, loading, error } = useLoad(() => getPlaylist(id), [id, pl.revision]);

  // Local copy so drag-reorder and remove feel instant; resynced whenever the server data reloads.
  const [entries, setEntries] = useState<PlaylistEntry[]>([]);
  useEffect(() => setEntries(data?.entries ?? []), [data]);

  const [name, setName] = useState("");
  const [confirmDelete, setConfirmDelete] = useState(false);
  const serverName = data?.playlist.name;
  useEffect(() => setName(serverName ?? ""), [serverName]);
  useEffect(() => setConfirmDelete(false), [id]);

  if (!data) {
    return loading ? null : <NotFound what="Playlist" error={error} />;
  }
  const { playlist } = data;
  const tracks = entries.map((e) => e.track);

  const commitName = async () => {
    const next = name.trim();
    if (!next || next === playlist.name) {
      setName(playlist.name);
      return;
    }
    try {
      await pl.rename(id, next);
    } catch (e) {
      pl.notify(`Rename failed: ${e}`);
      setName(playlist.name);
    }
  };

  const reorder = async (from: number, to: number) => {
    const next = [...entries];
    const [moved] = next.splice(from, 1);
    next.splice(to, 0, moved);
    setEntries(next);
    try {
      await reorderPlaylist(id, next.map((e) => e.entryId));
      await pl.touch();
    } catch (e) {
      pl.notify(`Reorder failed: ${e}`);
      await pl.touch(); // reload the real order
    }
  };

  const remove = async (index: number) => {
    const entry = entries[index];
    setEntries(entries.filter((_, i) => i !== index));
    try {
      await removeFromPlaylist(id, entry.entryId);
    } catch (e) {
      pl.notify(`Remove failed: ${e}`);
    }
    await pl.touch();
  };

  const del = async () => {
    try {
      await pl.remove(id);
      navigate({ name: "playlists" }, { replace: true });
    } catch (e) {
      pl.notify(`Delete failed: ${e}`);
    }
  };

  const exportFile = async () => {
    try {
      const path = await pickPlaylistSavePath(playlist.name);
      if (!path) return;
      const n = await exportPlaylist(id, path);
      pl.notify(`Exported ${n} song${n === 1 ? "" : "s"}`);
    } catch (e) {
      pl.notify(`Export failed: ${e}`);
    }
  };

  return (
    <div className="pb-8">
      <PageHeader
        cover={<PlaylistCover artPaths={playlist.artPaths} className="h-56 w-56 shadow-2xl" />}
        kind="Playlist"
        title={
          <input
            value={name}
            onChange={(e) => setName(e.target.value)}
            onBlur={() => void commitName()}
            onKeyDown={(e) => {
              if (e.key === "Enter") e.currentTarget.blur();
              if (e.key === "Escape") {
                setName(playlist.name);
                e.currentTarget.blur();
              }
            }}
            aria-label="Playlist name"
            maxLength={100}
            className="w-full min-w-0 rounded bg-transparent px-1 -mx-1 outline-none hover:bg-white/10 focus:bg-white/10"
          />
        }
        meta={
          <span>
            {playlist.trackCount} song{playlist.trackCount === 1 ? "" : "s"}
            {playlist.trackCount > 0 && (
              <>
                {" "}
                <Dot /> {formatTotalDuration(playlist.durationMs)}
              </>
            )}
          </span>
        }
      />

      <div className="flex items-center gap-4 px-6 pb-4">
        <PlayActions tracks={tracks} />
        <button onClick={() => void exportFile()} className="text-sm text-neutral-400 hover:text-white">
          Export
        </button>
        {confirmDelete ? (
          <div className="flex items-center gap-2 text-sm">
            <span className="text-neutral-300">Delete this playlist?</span>
            <button onClick={() => void del()} className="rounded-full bg-red-500 px-3 py-1.5 font-bold text-white hover:bg-red-400">
              Delete
            </button>
            <button onClick={() => setConfirmDelete(false)} className="px-2 py-1.5 text-neutral-300 hover:text-white">
              Cancel
            </button>
          </div>
        ) : (
          <button onClick={() => setConfirmDelete(true)} className="text-sm text-neutral-400 hover:text-white">
            Delete playlist
          </button>
        )}
      </div>

      <div className="px-6">
        {tracks.length === 0 ? (
          <div className="flex min-h-48 flex-col items-center justify-center gap-2 text-center">
            <h3 className="text-xl font-bold">This playlist is empty</h3>
            <p className="text-neutral-400">
              Add songs from Your Library or Search using the “⋯” menu, or by right-clicking a song.
            </p>
          </div>
        ) : (
          <TrackTable
            tracks={tracks}
            keys={entries.map((e) => e.entryId)}
            addedAt={entries.map((e) => e.addedAt)}
            onRemove={(i) => void remove(i)}
            onReorder={(from, to) => void reorder(from, to)}
          />
        )}
      </div>
    </div>
  );
}
