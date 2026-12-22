import { useState } from "react";
import {
  formatDuration,
  getAlbumDetail,
  getTrack,
  getTrackFileInfo,
  getTrackStats,
  type Track,
} from "../lib/api";
import { usePlayback } from "../lib/playback";
import { useLoad } from "../lib/useLoad";
import ZoomableCover from "../components/ZoomableCover";
import ArtistNames from "../components/ArtistNames";
import { AlbumLink } from "../components/EntityLink";
import { CertBadge } from "../lib/certifications";
import { useDisplayTitle } from "../lib/settings";
import NotFound from "../components/NotFound";
import PageHeader, { Dot } from "../components/PageHeader";
import PlaylistPicker from "../components/PlaylistPicker";
import TrackTable from "../components/TrackTable";
import { FileDetails, TrackSummaryDetails } from "../components/TrackDetails";

export default function Song({ id }: { id: number }) {
  const pb = usePlayback();
  const displayTitle = useDisplayTitle();
  const [picking, setPicking] = useState(false);
  const [showMore, setShowMore] = useState(false);
  const { data, loading, error } = useLoad(async () => {
    const track = await getTrack(id);
    if (!track) return null;
    const [stats, album, fileInfo] = await Promise.all([
      getTrackStats(id),
      getAlbumDetail(track.album, track.albumArtist),
      getTrackFileInfo(id),
    ]);
    return { track, stats, fileInfo, albumTracks: album?.tracks ?? [track] };
  }, [id]);

  if (!data) {
    return loading ? null : <NotFound what="Song" error={error} />;
  }
  const { track, stats, fileInfo, albumTracks } = data;

  // Play the song in the context of its album so "next" continues naturally.
  const play = () => {
    const index = albumTracks.findIndex((t) => t.id === track.id);
    pb.playContext(albumTracks, Math.max(index, 0));
  };
  const others: Track[] = albumTracks.filter((t) => t.id !== track.id);

  return (
    <div className="pb-8">
      <PageHeader
        cover={<ZoomableCover path={track.artPath} className="h-56 w-56 shadow-2xl" />}
        kind="Song"
        title={displayTitle(track.title)}
        meta={
          <>
            <ArtistNames artists={track.artists} className="font-bold text-white" />
            <Dot />
            <AlbumLink album={track.album} artist={track.albumArtist} />
            {track.year && (
              <>
                <Dot />
                <span>{track.year}</span>
              </>
            )}
            <Dot />
            <span>{formatDuration(track.durationMs)}</span>
            <CertBadge kind="song" plays={stats.playCount} />
          </>
        }
      />

      <div className="relative flex items-center gap-3 px-6 pb-6">
        <button
          onClick={play}
          aria-label="Play"
          className="flex h-14 w-14 items-center justify-center rounded-full bg-green-500 text-black transition-transform hover:scale-105"
        >
          <svg viewBox="0 0 24 24" className="h-7 w-7 fill-current">
            <path d="M8 5v14l11-7z" />
          </svg>
        </button>
        <button
          onClick={() => pb.addToQueue(track)}
          className="rounded-full border border-neutral-500 px-4 py-2 text-sm font-bold hover:border-white"
        >
          Add to queue
        </button>
        <div className="relative">
          <button
            onClick={() => setPicking((p) => !p)}
            aria-expanded={picking}
            className="rounded-full border border-neutral-500 px-4 py-2 text-sm font-bold hover:border-white"
          >
            Add to playlist
          </button>
          {picking && (
            <div className="absolute left-0 top-full z-20 mt-2 w-56 rounded-md bg-neutral-800 shadow-xl ring-1 ring-white/10">
              <PlaylistPicker trackIds={[track.id]} onDone={() => setPicking(false)} />
            </div>
          )}
        </div>
      </div>

      <section className="px-6 pb-8">
        <h3 className="mb-3 text-2xl font-bold">Details</h3>
        <TrackSummaryDetails track={track} stats={stats} />
        <button
          onClick={() => setShowMore((m) => !m)}
          aria-expanded={showMore}
          className="mt-4 text-sm font-bold text-neutral-300 hover:text-white hover:underline"
        >
          {showMore ? "See less" : "See more..."}
        </button>
        {showMore && <FileDetails track={track} info={fileInfo} />}
      </section>

      {others.length > 0 && (
        <section className="px-6">
          <h3 className="mb-2 text-2xl font-bold">More from {track.album}</h3>
          <TrackTable tracks={others} showArtist={false} showAlbum={false} />
        </section>
      )}
    </div>
  );
}
