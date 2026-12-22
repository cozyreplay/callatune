/**
 * Update checking and installing. Releases are read from GitHub (see `plugins.updater` in
 * tauri.conf.json); downloads are only installed if their signature matches the app's public key.
 */
import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import UpdateDialog from "../components/UpdateDialog";

const RELEASES_URL = "https://github.com/cozyreplay/callatune/releases/latest";
/** How often to look again while the app stays open. */
const RECHECK_MS = 6 * 60 * 60 * 1000;

export type InstallState =
  | { step: "ready" }
  | { step: "downloading"; fraction: number | null }
  | { step: "installing" }
  | { step: "failed"; message: string };

export interface Offer {
  version: string;
  currentVersion: string;
  notes: string;
  /** A made-up update shown from Developer Mode; nothing is downloaded or installed. */
  example: boolean;
}

interface Ctx {
  /** The running app's version, once known. */
  version: string;
  checking: boolean;
  /** Result of the last check the user asked for. */
  status: string | null;
  checkNow: () => Promise<void>;
  showExample: () => void;
}

const UpdateContext = createContext<Ctx | null>(null);

export function useUpdates(): Ctx {
  const ctx = useContext(UpdateContext);
  if (!ctx) throw new Error("useUpdates must be used inside UpdateProvider");
  return ctx;
}

export function UpdateProvider({ children }: { children: ReactNode }) {
  const [version, setVersion] = useState("");
  const [checking, setChecking] = useState(false);
  const [status, setStatus] = useState<string | null>(null);
  const [offer, setOffer] = useState<Offer | null>(null);
  const [install, setInstall] = useState<InstallState>({ step: "ready" });
  const update = useRef<Update | null>(null);
  /** Versions answered with "Later", so the background check doesn't ask again until restart. */
  const dismissed = useRef(new Set<string>());
  /** True while the popup is up, so a check can't swap the update out from under it. */
  const open = useRef(false);
  const timers = useRef<number[]>([]);

  useEffect(() => {
    getVersion().then(setVersion).catch(() => {});
  }, []);

  const present = useCallback((next: Offer) => {
    open.current = true;
    setInstall({ step: "ready" });
    setOffer(next);
  }, []);

  /** `manual` checks report their result and offer the update even if it was put off earlier. */
  const run = useCallback(
    async (manual: boolean) => {
      if (open.current) return;
      if (manual) {
        setChecking(true);
        setStatus(null);
      }
      try {
        const found = await check({ timeout: 20_000 });
        if (!found) {
          if (manual) setStatus("You're on the latest version.");
          return;
        }
        if (manual) setStatus(`Version ${found.version} is available.`);
        if (open.current || (!manual && dismissed.current.has(found.version))) return;
        update.current = found;
        present({
          version: found.version,
          currentVersion: found.currentVersion,
          notes: found.body?.trim() ?? "",
          example: false,
        });
      } catch (e) {
        // Background checks stay quiet: being offline is not worth a message.
        if (manual) setStatus(`Couldn't check for updates: ${e}`);
      } finally {
        if (manual) setChecking(false);
      }
    },
    [present],
  );

  // Check shortly after launch, then every few hours. Development builds can't be updated.
  useEffect(() => {
    if (import.meta.env.DEV) return;
    const auto = async () => {
      // Read from the database so a slow settings load can't override the user's choice.
      const saved = await invoke<Record<string, string>>("get_settings").catch(() => null);
      if (saved && saved.autoUpdateCheck !== "false") await run(false);
    };
    const first = window.setTimeout(auto, 3000);
    const repeat = window.setInterval(auto, RECHECK_MS);
    return () => {
      window.clearTimeout(first);
      window.clearInterval(repeat);
    };
  }, [run]);

  const stopExample = () => {
    timers.current.forEach(window.clearTimeout);
    timers.current = [];
  };
  useEffect(() => stopExample, []);

  const close = () => {
    stopExample();
    if (offer && !offer.example) dismissed.current.add(offer.version);
    open.current = false;
    setOffer(null);
  };

  /** Acts out a download so the whole popup can be seen. */
  const playExample = () => {
    for (let i = 0; i <= 20; i++) {
      timers.current.push(
        window.setTimeout(() => setInstall({ step: "downloading", fraction: i / 20 }), i * 120),
      );
    }
    timers.current.push(window.setTimeout(() => setInstall({ step: "installing" }), 2600));
    timers.current.push(window.setTimeout(close, 4200));
  };

  const accept = async () => {
    if (!offer) return;
    setInstall({ step: "downloading", fraction: null });
    if (offer.example) return playExample();
    const found = update.current;
    if (!found) return;
    try {
      let total = 0;
      let done = 0;
      await found.download((e) => {
        if (e.event === "Started") total = e.data.contentLength ?? 0;
        else if (e.event === "Progress") {
          done += e.data.chunkLength;
          setInstall({ step: "downloading", fraction: total ? Math.min(done / total, 1) : null });
        }
      });
      setInstall({ step: "installing" });
      // On Windows the installer closes the app itself; elsewhere we restart it.
      await found.install();
      await relaunch();
    } catch (e) {
      setInstall({ step: "failed", message: String(e) });
    }
  };

  const showExample = () => {
    if (open.current) return;
    const [major, minor] = (version || "0.1.0").split(".").map(Number);
    present({
      version: `${major}.${minor + 1}.0`,
      currentVersion: version || "0.1.0",
      notes: "This is an example of the update popup.\n• Release notes from GitHub appear here\n• Nothing will be downloaded or installed",
      example: true,
    });
  };

  return (
    <UpdateContext.Provider value={{ version, checking, status, checkNow: () => run(true), showExample }}>
      {children}
      {offer && (
        <UpdateDialog
          offer={offer}
          install={install}
          onAccept={() => void accept()}
          onClose={close}
          onDownloadPage={() => void openUrl(RELEASES_URL)}
        />
      )}
    </UpdateContext.Provider>
  );
}
