import { useEffect, useState } from "react";
import { clearArtistImage, fetchDeezerAvatar, getArtistDetail, pickImage, setArtistImage, type ArtistImageKind } from "../lib/api";
import { useSettings } from "../lib/settings";
import { useLoad } from "../lib/useLoad";
import AlbumCard, { CARD_GRID } from "../components/AlbumCard";
import ArtistBanner from "../components/ArtistBanner";
import CoverArt from "../components/CoverArt";
import NotFound from "../components/NotFound";
import PageHeader from "../components/PageHeader";
import PlayActions from "../components/PlayActions";
import TrackTable from "../components/TrackTable";

const POPULAR_COUNT = 5;

export default function Artist({ artist }: { artist: string }) {
  const { artistLayout, artistSameImage, artistSeparateReset, deezerAvatars } = useSettings().settings;
  const [version, setVersion] = useState(0);
  const [imageError, setImageError] = useState<string | null>(null);
  const { data, loading, error } = useLoad(() => getArtistDetail(artist), [artist, version]);

  // This page being open is the only thing that triggers a Deezer lookup. It waits for this
  // artist's data so an uploaded avatar can rule it out (and resetting that avatar allows it).
  const wantsDeezer =
    deezerAvatars && artistLayout === "circle" && data?.summary.name === artist && !data.summary.hasCustomImage;
  useEffect(() => {
    if (!wantsDeezer) return;
    let cancelled = false;
    fetchDeezerAvatar(artist).then(
      (saved) => saved && !cancelled && setVersion((v) => v + 1),
      (e) => !cancelled && setImageError(String(e)),
    );
    return () => {
      cancelled = true;
    };
  }, [artist, wantsDeezer]);

  const changePicture = async (kind: ArtistImageKind) => {
    setImageError(null);
    try {
      const path = await pickImage();
      if (!path) return;
      await setArtistImage(artist, path, kind);
      setVersion((v) => v + 1);
    } catch (e) {
      setImageError(String(e));
    }
  };

  const resetPicture = async (kinds: ArtistImageKind[]) => {
    setImageError(null);
    try {
      for (const kind of kinds) await clearArtistImage(artist, kind);
      setVersion((v) => v + 1);
    } catch (e) {
      setImageError(String(e));
    }
  };

  if (!data) {
    return loading ? null : <NotFound what="Artist" error={error} />;
  }
  const { summary, albums, featuredOn, topTracks, allTracks } = data;
  // With few songs the "Popular" list would just repeat the full list below it.
  const showPopular = allTracks.length > POPULAR_COUNT;

  // Play starts on the Popular list and carries on through the artist's other songs.
  const popularIds = new Set(topTracks.map((t) => t.id));
  const popularFirst = [...topTracks, ...allTracks.filter((t) => !popularIds.has(t.id))];

  const pictureSlots: { kind: ArtistImageKind; change: string }[] = artistSameImage
    ? [{ kind: "avatar", change: "Change picture" }]
    : [
        { kind: "avatar", change: "Change avatar" },
        { kind: "banner", change: "Change banner" },
      ];

  // Reset buttons come last. Combined (default): one button clearing every custom picture.
  const resetButtons: { label: string; kinds: ArtistImageKind[] }[] = [];
  if (!artistSeparateReset) {
    const kinds: ArtistImageKind[] = [];
    if (summary.hasCustomImage) kinds.push("avatar");
    if (summary.hasCustomBanner) kinds.push("banner");
    if (kinds.length > 0) resetButtons.push({ label: "Reset to default", kinds });
  } else if (artistSameImage) {
    if (summary.hasCustomImage) resetButtons.push({ label: "Reset to default", kinds: ["avatar"] });
  } else {
    if (summary.hasCustomImage) resetButtons.push({ label: "Reset avatar", kinds: ["avatar"] });
    if (summary.hasCustomBanner) resetButtons.push({ label: "Reset banner", kinds: ["banner"] });
  }

  const meta = (
    <span>
      {summary.albumCount} album{summary.albumCount === 1 ? "" : "s"} • {summary.trackCount} song
      {summary.trackCount === 1 ? "" : "s"}
    </span>
  );

  return (
    <div className="pb-8">
      {artistLayout === "banner" ? (
        <ArtistBanner
          name={summary.name}
          imagePath={artistSameImage ? summary.artPath : summary.bannerPath}
          meta={meta}
        />
      ) : (
        <PageHeader
          cover={<CoverArt path={summary.artPath} className="h-56 w-56 !rounded-full shadow-2xl" />}
          kind="Artist"
          title={summary.name}
          meta={meta}
        />
      )}
      <div className="flex flex-wrap items-center gap-3 px-6 py-4">
        <PlayActions tracks={allTracks} playOrder={showPopular ? popularFirst : undefined} />
        {pictureSlots.map((s) => (
          <button
            key={s.kind}
            onClick={() => void changePicture(s.kind)}
            className="rounded-full border border-neutral-500 px-4 py-2 text-sm font-bold hover:border-white"
          >
            {s.change}
          </button>
        ))}
        {resetButtons.map((r) => (
          <button
            key={r.label}
            onClick={() => void resetPicture(r.kinds)}
            className="rounded-full px-3 py-2 text-sm font-bold text-neutral-300 hover:text-white hover:underline"
          >
            {r.label}
          </button>
        ))}
        {imageError && <span className="text-sm text-red-400">{imageError}</span>}
      </div>

      {showPopular && (
        <section className="px-6 pb-6">
          <h3 className="mb-2 text-2xl font-bold">Popular</h3>
          <TrackTable tracks={topTracks} showArtist={false} />
        </section>
      )}

      {albums.length > 0 && (
        <section className="px-6 pb-6">
          <h3 className="mb-3 text-2xl font-bold">Discography</h3>
          <div className={CARD_GRID}>
            {albums.map((a) => (
              <AlbumCard key={`${a.album}\0${a.artist}`} album={a} showArtist={false} />
            ))}
          </div>
        </section>
      )}

      {featuredOn.length > 0 && (
        <section className="px-6 pb-6">
          <h3 className="mb-3 text-2xl font-bold">Featured On</h3>
          <div className={CARD_GRID}>
            {featuredOn.map((a) => (
              <AlbumCard key={`${a.album}\0${a.artist}`} album={a} />
            ))}
          </div>
        </section>
      )}

      <section className="px-6">
        <h3 className="mb-2 text-2xl font-bold">All songs</h3>
        <TrackTable tracks={allTracks} showArtist={false} />
      </section>
    </div>
  );
}
