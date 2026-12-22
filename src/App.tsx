import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import Sidebar from "./components/Sidebar";
import TopBar from "./components/TopBar";
import NowPlayingBar from "./components/NowPlayingBar";
import QueuePanel from "./components/QueuePanel";
import NowPlayingPanel from "./components/NowPlayingPanel";
import { PlaybackProvider, usePlayback } from "./lib/playback";
import { NavProvider, useNav } from "./lib/nav";
import { PlaylistsProvider, usePlaylists } from "./lib/playlists";
import { SettingsProvider, useSettings } from "./lib/settings";
import { useTextDrag } from "./lib/textDrag";
import { UpdateProvider } from "./lib/updates";
import { ScrollContext } from "./lib/scroll";
import Home from "./views/Home";
import Library from "./views/Library";
import Charts from "./views/Charts";
import Stats from "./views/Stats";
import Search from "./views/Search";
import Album from "./views/Album";
import Artist from "./views/Artist";
import Song from "./views/Song";
import Lyrics from "./views/Lyrics";
import Playlists from "./views/Playlists";
import Playlist from "./views/Playlist";
import Settings from "./views/Settings";
import {
  clearLibrary,
  getFolders,
  getLibraryStats,
  getTracks,
  pickFolder,
  removeFolder,
  rescanFolder,
  scanLibrary,
  type Folder,
  type LibraryStats,
  type ScanSummary,
  type Track,
} from "./lib/api";

/** The now-playing sidebar: appears when a song starts, until closed; the queue takes its place. */
function RightPanel() {
  const hasTrack = usePlayback().state.track !== null;
  const [open, setOpen] = useState(true);
  // Playing something after a stop (or on launch) brings it back.
  useEffect(() => {
    if (hasTrack) setOpen(true);
  }, [hasTrack]);
  return hasTrack && open ? <NowPlayingPanel onClose={() => setOpen(false)} /> : null;
}

function Shell() {
  const { route } = useNav();
  const playlists = usePlaylists();
  useTextDrag(useSettings().settings.dragText);
  const [tracks, setTracks] = useState<Track[]>([]);
  const [stats, setStats] = useState<LibraryStats | null>(null);
  const [scanning, setScanning] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [queueOpen, setQueueOpen] = useState(false);
  const [folders, setFolders] = useState<Folder[]>([]);
  // State (not a ref) so virtualized lists re-render once the scroller exists.
  const [scroller, setScroller] = useState<HTMLElement | null>(null);

  const refreshPlaylists = playlists.refresh;
  const refresh = useCallback(async () => {
    const [t, s, f] = await Promise.all([getTracks(), getLibraryStats(), getFolders()]);
    setTracks(t);
    setStats(s);
    setFolders(f);
    // Removed tracks also disappear from playlists.
    await refreshPlaylists();
  }, [refreshPlaylists]);

  useEffect(() => {
    refresh().catch((e) => setMessage(`Failed to load library: ${e}`));
  }, [refresh]);

  // Artist separator settings re-split every track's artists in the backend: reload what we hold.
  useEffect(() => {
    const unlisten = listen("library-updated", () => {
      refresh().catch((e) => setMessage(`Failed to reload library: ${e}`));
    });
    return () => {
      void unlisten.then((off) => off());
    };
  }, [refresh]);

  // New page, new scroll position.
  const routeKey = JSON.stringify(route);
  useEffect(() => {
    scroller?.scrollTo({ top: 0 });
  }, [routeKey, scroller]);

  /** Runs a scan-like action with the shared busy/message handling, then reloads the library. */
  const runScan = async (action: () => Promise<ScanSummary>, failure: string) => {
    try {
      setScanning(true);
      setMessage(null);
      const r = await action();
      await refresh();
      setMessage(
        `Added ${r.added} song${r.added === 1 ? "" : "s"}` +
          (r.removed ? `, removed ${r.removed} missing` : "") +
          (r.kept ? `, kept ${r.kept} not found or unreadable (is the drive mounted?)` : "") +
          (r.skipped ? `, skipped ${r.skipped} unreadable file${r.skipped === 1 ? "" : "s"}` : "") +
          ".",
      );
    } catch (e) {
      setMessage(`${failure}: ${e}`);
    } finally {
      setScanning(false);
    }
  };

  const handleScan = async () => {
    const folder = await pickFolder();
    if (folder) await runScan(() => scanLibrary(folder), "Scan failed");
  };

  const handleRescan = (id: number) => runScan(() => rescanFolder(id), "Rescan failed");

  const handleRemoveFolder = async (id: number) => {
    try {
      const removed = await removeFolder(id);
      await refresh();
      setMessage(`Removed folder and ${removed} song${removed === 1 ? "" : "s"} from your library.`);
    } catch (e) {
      setMessage(`Remove failed: ${e}`);
    }
  };

  const handleClearLibrary = async () => {
    const removed = await clearLibrary();
    await refresh();
    setMessage(`Removed all folders and ${removed} song${removed === 1 ? "" : "s"} from your library.`);
  };

  return (
    <PlaybackProvider tracks={tracks}>
      <div className="flex h-screen flex-col bg-black text-white">
        <div className="flex min-h-0 flex-1 gap-2 p-2 pb-0">
          <Sidebar />
          <main
            ref={setScroller}
            className="min-w-0 flex-1 overflow-y-auto rounded-lg bg-gradient-to-b from-neutral-800 to-neutral-900"
          >
            <ScrollContext.Provider value={scroller}>
              <TopBar />
              {route.name === "home" && (
                <Home
                  stats={stats}
                  folders={folders}
                  scanning={scanning}
                  message={message}
                  onScan={handleScan}
                  onRescan={handleRescan}
                  onRemove={handleRemoveFolder}
                />
              )}
              {route.name === "library" && <Library tracks={tracks} tab={route.tab} genre={route.genre} />}
              {route.name === "charts" && <Charts />}
              {route.name === "stats" && <Stats />}
              {route.name === "search" && <Search q={route.q} />}
              {route.name === "album" && <Album album={route.album} artist={route.artist} />}
              {route.name === "artist" && <Artist artist={route.artist} />}
              {route.name === "song" && <Song id={route.id} />}
              {route.name === "lyrics" && <Lyrics />}
              {route.name === "playlists" && <Playlists />}
              {route.name === "playlist" && <Playlist id={route.id} />}
              {route.name === "settings" && (
                <Settings stats={stats} folderCount={folders.length} onClear={handleClearLibrary} />
              )}
            </ScrollContext.Provider>
          </main>
          {queueOpen ? (
            <QueuePanel onClose={() => setQueueOpen(false)} />
          ) : (
            <RightPanel />
          )}
        </div>
        <NowPlayingBar queueOpen={queueOpen} onToggleQueue={() => setQueueOpen((o) => !o)} />
      </div>
    </PlaybackProvider>
  );
}

function App() {
  return (
    <NavProvider>
      <SettingsProvider>
        <PlaylistsProvider>
          <UpdateProvider>
            <Shell />
          </UpdateProvider>
        </PlaylistsProvider>
      </SettingsProvider>
    </NavProvider>
  );
}

export default App;
