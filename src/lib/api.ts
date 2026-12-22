import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";

export interface Track {
  id: number;
  path: string;
  title: string;
  artist: string;
  album: string;
  durationMs: number;
  trackNo: number | null;
  year: number | null;
  artPath: string | null;
  /** Artist that owns the track's album (album identity is album + albumArtist). */
  albumArtist: string;
  /** Every artist on the track, primary first. `artist` is the raw tag text. */
  artists: string[];
}

export interface LibraryStats {
  tracks: number;
  artists: number;
  albums: number;
}

export interface ScanSummary {
  added: number;
  skipped: number;
  /** Tracks dropped because their files are gone from the folder. */
  removed: number;
  kept: number;
}

export interface Folder {
  id: number;
  path: string;
  trackCount: number;
  /** Epoch seconds, or null if never scanned. */
  lastScannedAt: number | null;
}

export const getFolders = () => invoke<Folder[]>("get_folders");
export const rescanFolder = (id: number) => invoke<ScanSummary>("rescan_folder", { id });
/** Removes the folder and its tracks from the library (files on disk are untouched). */
export const removeFolder = (id: number) => invoke<number>("remove_folder", { id });

/**
 * Wipes the whole library (songs, folders, play history, cached artwork) and stops playback.
 * Playlists are kept but emptied; files on disk are untouched. Resolves to the songs removed.
 */
export const clearLibrary = () => invoke<number>("clear_library");

export type PlayStatus = "playing" | "paused" | "stopped";
export type RepeatMode = "off" | "all" | "one";

export interface PlaybackState {
  status: PlayStatus;
  track: Track | null;
  positionMs: number;
  volume: number;
  /** The latest seek this state reflects. */
  seekSeq: number;
}

/** Queue as ids only; resolve against the library list. */
export interface QueueSnapshot {
  ids: number[];
  currentIndex: number | null;
  shuffle: boolean;
  repeat: RepeatMode;
}

export interface PlaybackErrorEvent {
  trackId: number | null;
  message: string;
}

export const playTracks = (ids: number[], startIndex: number) =>
  invoke<void>("play_tracks", { ids, startIndex });
export const pause = () => invoke<void>("pause");
export const resume = () => invoke<void>("resume");
export const seek = (positionMs: number, seq: number) => invoke<void>("seek", { positionMs, seq });
export const setVolume = (volume: number) => invoke<void>("set_volume", { volume });
export const nextTrack = () => invoke<void>("next_track");
export const prevTrack = () => invoke<void>("prev_track");
export const queueAdd = (ids: number[]) => invoke<void>("queue_add", { ids });
export const queuePlayNext = (ids: number[]) => invoke<void>("queue_play_next", { ids });
export const queueRemove = (index: number) => invoke<void>("queue_remove", { index });
export const queueClear = () => invoke<void>("queue_clear");
export const queueJump = (index: number) => invoke<void>("queue_jump", { index });
export const setShuffle = (enabled: boolean) => invoke<void>("set_shuffle", { enabled });
export const setRepeat = (mode: RepeatMode) => invoke<void>("set_repeat", { mode });
export const getPlaybackState = () => invoke<PlaybackState>("get_playback_state");
export const getQueue = () => invoke<QueueSnapshot>("get_queue");

export const getTracks = () => invoke<Track[]>("get_tracks");
export const getLibraryStats = () => invoke<LibraryStats>("get_library_stats");
export const scanLibrary = (path: string) =>
  invoke<ScanSummary>("scan_library", { path });

// ---- Browse: artists, albums, songs, search ----

export interface ArtistSummary {
  name: string;
  /** True when the user uploaded a picture (otherwise `artPath` is the first album's art). */
  hasCustomImage: boolean;
  trackCount: number;
  albumCount: number;
  artPath: string | null;
  /** Banner picture: uploaded banner, else the avatar (uploaded, then Deezer), else album art. */
  bannerPath: string | null;
  hasCustomBanner: boolean;
}

export interface AlbumSummary {
  album: string;
  artist: string;
  year: number | null;
  trackCount: number;
  durationMs: number;
  artPath: string | null;
  /** Most common genre among the album's tracks (from file metadata). */
  genre: string | null;
}

export interface ArtistDetail {
  summary: ArtistSummary;
  /** Albums where this artist is (one of) the album artist(s). */
  albums: AlbumSummary[];
  /** Other artists' albums that this artist appears on. */
  featuredOn: AlbumSummary[];
  topTracks: Track[];
  allTracks: Track[];
}

export interface AlbumDetail {
  summary: AlbumSummary;
  tracks: Track[];
}

export interface TrackStats {
  playCount: number;
  /** Epoch seconds of the latest counted listen. */
  lastPlayedAt: number | null;
  totalListenedMs: number;
}

export interface Playlist {
  id: number;
  name: string;
  trackCount: number;
  durationMs: number;
  /** Up to four distinct thumbnails for a mosaic cover. */
  artPaths: string[];
}

/** One row of a playlist; `entryId` is unique even when a track appears twice. */
export interface PlaylistEntry {
  entryId: number;
  /** Unix seconds when added to the playlist. */
  addedAt: number;
  track: Track;
}

export interface PlaylistDetail {
  playlist: Playlist;
  entries: PlaylistEntry[];
}

export interface SearchResults {
  tracks: Track[];
  artists: ArtistSummary[];
  albums: AlbumSummary[];
  playlists: Playlist[];
}

export const getArtists = () => invoke<ArtistSummary[]>("get_artists");
export const getAlbums = () => invoke<AlbumSummary[]>("get_albums");
export const getArtistDetail = (name: string) => invoke<ArtistDetail | null>("get_artist_detail", { name });
export const getAlbumDetail = (album: string, artist: string) =>
  invoke<AlbumDetail | null>("get_album_detail", { album, artist });
export const getTrack = (id: number) => invoke<Track | null>("get_track", { id });
export type AudioQuality = "Lossy" | "Lossless" | "Hi-Res";

/** Technical file details; fields are null until the track has been (re)scanned. */
export interface FileInfo {
  codec: string | null;
  bitDepth: number | null;
  /** Hz */
  sampleRate: number | null;
  /** kbps */
  bitrate: number | null;
  channels: number | null;
  /** Bytes */
  fileSize: number | null;
  quality: AudioQuality | null;
}

export const getTrackFileInfo = (id: number) => invoke<FileInfo | null>("get_track_file_info", { id });
export type ChartRange = "week" | "month" | "year" | "all";
export interface ChartTrack {
  track: Track;
  plays: number;
  /** All-time listens (certifications ignore the chart range). */
  totalPlays: number;
}
export interface ChartArtist {
  artist: ArtistSummary;
  plays: number;
}
export interface ChartAlbum {
  album: AlbumSummary;
  plays: number;
  /** All-time track listens on the album. */
  totalPlays: number;
}
export interface Charts {
  tracks: ChartTrack[];
  artists: ChartArtist[];
  albums: ChartAlbum[];
  summary: { plays: number; listenedMs: number; distinctTracks: number };
}
export const getCharts = (range: ChartRange, limit?: number) => invoke<Charts>("get_charts", { range, limit });
export interface StatTotals {
  plays: number;
  listenedMs: number;
  distinctTracks: number;
  distinctArtists: number;
}
export interface StatTrack {
  track: Track;
  plays: number;
  /** 1-based position the week before, or null if it wasn't played then. */
  prevRank: number | null;
}
export interface StatArtist {
  artist: ArtistSummary;
  plays: number;
  listenedMs: number;
  prevRank: number | null;
}
export interface ListeningStats {
  totals: StatTotals;
  previous: StatTotals;
  /** Milliseconds listened on each day of the week. */
  days: number[];
  /** Milliseconds listened by local hour of day. */
  hours: number[];
  topTracks: StatTrack[];
  topArtists: StatArtist[];
  /** Artists heard for the first time that week (a few of `newArtistCount`). */
  newArtists: ArtistSummary[];
  newArtistCount: number;
  newTrackCount: number;
  onRepeat: { track: Track; plays: number; playedAt: number } | null;
  streakDays: number;
  hasHistory: boolean;
}
/** `bounds` are the 8 local midnights (epoch seconds) delimiting the week's days. */
export const getListeningStats = (bounds: number[], prevStart: number) =>
  invoke<ListeningStats>("get_listening_stats", { bounds, prevStart });
export const getTrackStats =(id: number) => invoke<TrackStats>("get_track_stats", { id });
/** All-time track listens on an album. */
export const getAlbumPlays = (album: string, artist: string) =>
  invoke<number>("get_album_plays", { album, artist });
/** Developer mode: adds fake listens of a track; resolves to how many were added. */
export const inflatePlays = (trackId: number, count: number) =>
  invoke<number>("inflate_plays", { trackId, count });
export const searchLibrary = (query: string, limit?: number) =>
  invoke<SearchResults>("search_library", { query, limit });

// ---- Playlists ----

export const getPlaylists = () => invoke<Playlist[]>("get_playlists");
export const getPlaylist = (id: number) => invoke<PlaylistDetail | null>("get_playlist", { id });
export const createPlaylist = (name: string) => invoke<Playlist>("create_playlist", { name });
export const renamePlaylist = (id: number, name: string) => invoke<boolean>("rename_playlist", { id, name });
export const deletePlaylist = (id: number) => invoke<boolean>("delete_playlist", { id });
/** Resolves to how many tracks were actually added. */
export const addToPlaylist = (id: number, trackIds: number[]) =>
  invoke<number>("add_to_playlist", { id, trackIds });
export const removeFromPlaylist = (id: number, entryId: number) =>
  invoke<boolean>("remove_from_playlist", { id, entryId });
export interface ImportResult {
  playlist: Playlist;
  imported: number;
  /** Entries in the file that matched no song in the library. */
  missing: string[];
}
export const exportPlaylist = (id: number, path: string) => invoke<number>("export_playlist", { id, path });
export const importPlaylist = (path: string) => invoke<ImportResult>("import_playlist", { path });

export const reorderPlaylist = (id: number, entryIds: number[]) =>
  invoke<void>("reorder_playlist", { id, entryIds });

// ---- Settings ----

/** Raw key/value settings; structured values are JSON strings (see lib/settings.tsx). */
export const getSettings = () => invoke<Record<string, string>>("get_settings");
/** Mini player window (see src-tauri/src/mini_player.rs). */
export const openMiniPlayer = () => invoke<void>("open_mini_player");
export const closeMiniPlayer = () => invoke<void>("close_mini_player");
export const expandMainWindow = () => invoke<void>("expand_main_window");
export const quitApp = () => invoke<void>("quit_app");

export const setSetting = (key: string, value: string) => invoke<void>("set_setting", { key, value });

/** Copies the picked image into the app and uses it as the artist's picture. */
export type ArtistImageKind = "avatar" | "banner";
export const setArtistImage = (name: string, srcPath: string, kind: ArtistImageKind = "avatar") =>
  invoke<void>("set_artist_image", { name, srcPath, kind });
/** Back to the default picture. */
export const clearArtistImage = (name: string, kind: ArtistImageKind = "avatar") =>
  invoke<void>("clear_artist_image", { name, kind });

/**
 * Looks up this artist's picture on Deezer if the settings allow it and none is cached.
 * Call only when the user opens the artist's page. Resolves to true when a picture was saved.
 */
export const fetchDeezerAvatar = (name: string) => invoke<boolean>("fetch_deezer_avatar", { name });

// ---- Lyrics (from LRCLIB) ----

export interface LyricLine {
  timeMs: number;
  /** Empty for an instrumental break. */
  text: string;
}
export interface Lyrics {
  instrumental: boolean;
  plain: string | null;
  /** Timed lines, if a synced version exists. */
  synced: LyricLine[] | null;
}
/** Resolves to null when there are no lyrics. `refresh` ignores anything cached. */
export const getLyrics = (id: number, refresh = false) => invoke<Lyrics | null>("get_lyrics", { id, refresh });
export const getLyricsCacheCount = () => invoke<number>("get_lyrics_cache_count");
export const clearLyricsCache = () => invoke<void>("clear_lyrics_cache");

export function formatTotalDuration(ms: number): string {
  const mins = Math.round(ms / 60000);
  if (mins < 60) return `${mins} min`;
  return `${Math.floor(mins / 60)} hr ${mins % 60} min`;
}

/** Turns a cached thumbnail path into an asset-protocol URL (never base64 over IPC). */
export const artUrl = (path: string | null): string | null =>
  path ? convertFileSrc(path) : null;

/** Opens a native folder picker; resolves to null if cancelled. */
export async function pickFolder(): Promise<string | null> {
  const result = await open({ directory: true, multiple: false });
  return typeof result === "string" ? result : null;
}

/** File filters are case-sensitive on Linux, so list the uppercase spellings too. */
const anyCase = (...extensions: string[]) => [...extensions, ...extensions.map((e) => e.toUpperCase())];

/** Opens a native picker for a playlist file; resolves to null if cancelled. */
export async function pickPlaylistFile(): Promise<string | null> {
  const result = await open({
    multiple: false,
    filters: [{ name: "Playlists", extensions: anyCase("m3u8", "m3u", "pls") }],
  });
  return typeof result === "string" ? result : null;
}

/** Opens a native save dialog for an exported playlist; resolves to null if cancelled. */
export async function pickPlaylistSavePath(name: string): Promise<string | null> {
  const safe = name.replace(/[\\/:*?"<>|]/g, "_").trim() || "playlist";
  const path = await save({
    defaultPath: `${safe}.m3u8`,
    filters: [{ name: "M3U8 playlist", extensions: anyCase("m3u8") }],
  });
  // The Linux dialog doesn't add the extension itself.
  return path && !/\.m3u8?$/i.test(path) ? `${path}.m3u8` : path;
}

/** Opens a native image picker; resolves to null if cancelled. */
export async function pickImage(): Promise<string | null> {
  const result = await open({
    multiple: false,
    filters: [{ name: "Images", extensions: anyCase("jpg", "jpeg", "png", "webp") }],
  });
  return typeof result === "string" ? result : null;
}

export function formatSampleRate(hz: number): string {
  return `${(hz / 1000).toFixed(hz % 1000 === 0 ? 0 : 1)} kHz`;
}

export function formatFileSize(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function formatChannels(n: number): string {
  return n === 1 ? "Mono" : n === 2 ? "Stereo" : `${n} channels`;
}

export function formatDuration(ms: number): string {
  const total = Math.round(ms / 1000);
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${s.toString().padStart(2, "0")}`;
}
