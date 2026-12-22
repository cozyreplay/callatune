import { importPlaylist, pickPlaylistFile } from "../lib/api";
import { useNav } from "../lib/nav";
import { usePlaylists } from "../lib/playlists";
import { CARD_GRID } from "../components/AlbumCard";
import PlaylistCard from "../components/PlaylistCard";

export default function Playlists() {
  const pl = usePlaylists();
  const { navigate } = useNav();

  const create = async () => {
    try {
      const p = await pl.create(`New playlist ${pl.playlists.length + 1}`);
      navigate({ name: "playlist", id: p.id });
    } catch (e) {
      pl.notify(`Couldn't create playlist: ${e}`);
    }
  };

  const importFile = async () => {
    try {
      const path = await pickPlaylistFile();
      if (!path) return;
      const r = await importPlaylist(path);
      await pl.refresh();
      const skipped = r.missing.length;
      pl.notify(
        skipped
          ? `Imported ${r.imported} song${r.imported === 1 ? "" : "s"}; ${skipped} not found in your library`
          : `Imported ${r.imported} song${r.imported === 1 ? "" : "s"}`,
      );
      navigate({ name: "playlist", id: r.playlist.id });
    } catch (e) {
      pl.notify(`Import failed: ${e}`);
    }
  };

  return (
    <div className="px-6 pb-8 pt-2">
      <div className="mb-4 flex items-center justify-between">
        <h2 className="text-3xl font-extrabold">Playlists</h2>
        <div className="flex items-center gap-2">
        <button
          onClick={() => void importFile()}
          className="rounded-full border border-white/30 px-4 py-2 text-sm font-bold text-white transition-transform hover:scale-105"
        >
          Import
        </button>
        <button
          onClick={() => void create()}
          className="rounded-full bg-white px-4 py-2 text-sm font-bold text-black transition-transform hover:scale-105"
        >
          New playlist
        </button>
        </div>
      </div>
      {pl.playlists.length === 0 ? (
        <div className="flex min-h-64 flex-col items-center justify-center gap-2 text-center">
          <h3 className="text-2xl font-bold">No playlists yet</h3>
          <p className="text-neutral-400">
            Create one, then add songs from anywhere with the “⋯” menu or by right-clicking a song.
          </p>
        </div>
      ) : (
        <div className={CARD_GRID}>
          {pl.playlists.map((p) => (
            <PlaylistCard key={p.id} playlist={p} />
          ))}
        </div>
      )}
    </div>
  );
}
