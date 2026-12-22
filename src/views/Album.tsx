import { formatTotalDuration, getAlbumDetail, getAlbumPlays } from "../lib/api";
import { useLoad } from "../lib/useLoad";
import ZoomableCover from "../components/ZoomableCover";
import ArtistNames from "../components/ArtistNames";
import { CertBadge } from "../lib/certifications";
import { splitList, useSettings } from "../lib/settings";
import NotFound from "../components/NotFound";
import PageHeader, { Dot } from "../components/PageHeader";
import PlayActions from "../components/PlayActions";
import TrackTable from "../components/TrackTable";

export default function Album({ album, artist }: { album: string; artist: string }) {
  const { artistSeparators, artistExceptions } = useSettings().settings;
  const { data, loading, error } = useLoad(async () => {
    const [detail, plays] = await Promise.all([getAlbumDetail(album, artist), getAlbumPlays(album, artist)]);
    return detail && { ...detail, plays };
  }, [album, artist]);

  if (!data) {
    return loading ? null : <NotFound what="Album" error={error} />;
  }
  const { summary, tracks, plays } = data;

  return (
    <div className="pb-8">
      <PageHeader
        cover={<ZoomableCover path={summary.artPath} className="h-56 w-56 shadow-2xl" />}
        kind="Album"
        title={summary.album}
        meta={
          <>
            <ArtistNames artists={splitList(summary.artist, artistSeparators, artistExceptions)} className="font-bold text-white" />
            {summary.year && (
              <>
                <Dot />
                <span>{summary.year}</span>
              </>
            )}
            <Dot />
            <span>
              {summary.trackCount} song{summary.trackCount === 1 ? "" : "s"}, {formatTotalDuration(summary.durationMs)}
            </span>
            <CertBadge kind="album" plays={plays} trackCount={summary.trackCount} />
          </>
        }
      />
      <div className="px-6 pb-4">
        <PlayActions tracks={tracks} />
      </div>
      <div className="px-6">
        <TrackTable tracks={tracks} showArtist={false} showAlbum={false} />
      </div>
    </div>
  );
}
