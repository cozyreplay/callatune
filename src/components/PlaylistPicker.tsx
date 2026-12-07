import { usePlaylists } from "../lib/playlists";

/** List of playlists (plus "New playlist") that adds `trackIds` to the chosen one. */
export default function PlaylistPicker({ trackIds, onDone }: { trackIds: number[]; onDone: () => void }) {
  const pl = usePlaylists();

  const addTo = async (id: number) => {
    onDone();
    await pl.addTracks(id, trackIds);
  };

  const createAndAdd = async () => {
    onDone();
    try {
      const p = await pl.create(`New playlist ${pl.playlists.length + 1}`);
      await pl.addTracks(p.id, trackIds);
    } catch (e) {
      pl.notify(`Couldn't create playlist: ${e}`);
    }
  };

  return (
    <div className="max-h-64 overflow-y-auto py-1">
      <button
        onClick={createAndAdd}
        className="block w-full px-3 py-2 text-left text-sm font-semibold text-white hover:bg-white/10"
      >
        + New playlist
      </button>
      {pl.playlists.length > 0 && <div className="my-1 border-t border-neutral-700" />}
      {pl.playlists.map((p) => (
        <button
          key={p.id}
          onClick={() => addTo(p.id)}
          className="block w-full truncate px-3 py-2 text-left text-sm text-neutral-200 hover:bg-white/10"
        >
          {p.name}
        </button>
      ))}
    </div>
  );
}
