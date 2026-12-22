import { listen } from "@tauri-apps/api/event";
import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { EQ_BANDS, EQ_FLAT, EQ_RANGE } from "./eq";
import { getSettings, setSetting, type ChartRange } from "./api";

export type ArtistLayout = "circle" | "banner";

/** Gemstone is the dark Spotify-style look; Classic is a flat, light, WPF-style one (see App.css). */
export type Theme = "gemstone" | "classic";

export const THEMES: { id: Theme; name: string; blurb: string }[] = [
  { id: "gemstone", name: "Gemstone", blurb: "The dark, rounded look CallaTune ships with." },
  { id: "classic", name: "Classic", blurb: "Flat, square and light, like a Windows desktop (WPF) app." },
];

/** Each theme has a dark and a light variant; Gemstone defaults to dark, Classic to light. */
export type ThemeMode = "dark" | "light";

export const DEFAULT_MODES: Record<Theme, ThemeMode> = { gemstone: "dark", classic: "light" };

export const modeKey = (t: Theme) => (t === "gemstone" ? "gemstoneMode" : "classicMode") as "gemstoneMode" | "classicMode";

const THEME_CACHE = "callatune-theme";

/** Puts the theme and its variant on <html> so App.css can restyle everything; cached locally to avoid a flash on launch. */
export function applyTheme(theme: Theme, mode: ThemeMode) {
  document.documentElement.dataset.theme = theme;
  document.documentElement.dataset.mode = mode;
  try {
    localStorage.setItem(THEME_CACHE, `${theme}:${mode}`);
  } catch {
    /* storage unavailable: the setting still loads from the database */
  }
}

/** Applies the last used theme immediately, before settings finish loading. */
export function applyCachedTheme() {
  let theme: Theme = "gemstone";
  let mode: ThemeMode = DEFAULT_MODES.gemstone;
  try {
    const [t, m] = (localStorage.getItem(THEME_CACHE) ?? "").split(":");
    if (t === "classic") theme = "classic";
    mode = m === "light" || m === "dark" ? m : DEFAULT_MODES[theme];
  } catch {
    /* use defaults */
  }
  document.documentElement.dataset.theme = theme;
  document.documentElement.dataset.mode = mode;
}

export type CloseBehavior = "whilePlaying" | "always" | "quit";

export interface AppSettings {
  /** Visual theme. */
  theme: Theme;
  /** Dark or light variant of each theme. */
  gemstoneMode: ThemeMode;
  classicMode: ThemeMode;
  /** What closing the main window does: stay in the background (while playing / always) or quit. */
  closeBehavior: CloseBehavior;
  /** The mini player can be used at all. */
  miniEnabled: boolean;
  /** Open the mini player when the window is closed to the background. */
  miniOnClose: boolean;
  /** Open the mini player when you click away from the app. */
  miniOnBlur: boolean;
  /** Open the mini player when the app is minimized. */
  miniOnMinimize: boolean;
  /** Automatic triggers only open the mini player while a song is playing. */
  miniOnlyWhenPlaying: boolean;
  /** Put the mini player away when you come back to the main window. */
  miniAutoHide: boolean;
  /** Keep the mini player above other windows. */
  miniAlwaysOnTop: boolean;
  /** Queue the next song ahead of time so there's no silence between tracks. */
  gapless: boolean;
  /** Seconds the ending song fades out while the next fades in; 0 turns crossfade off. */
  crossfadeSeconds: number;
  /** Don't crossfade between songs on the same album (keeps live and continuous albums intact). */
  crossfadeSkipAlbum: boolean;
  artistLayout: ArtistLayout;
  /** Use one picture for both the circle avatar and the banner (otherwise each has its own). */
  artistSameImage: boolean;
  /** Show a reset button per picture instead of one that resets both. */
  artistSeparateReset: boolean;
  /** Fetch an artist's circle avatar from Deezer when their page is opened. */
  deezerAvatars: boolean;
  /** Separators splitting one artist tag into several artists, e.g. ";". */
  artistSeparators: string[];
  /** Separators splitting the names inside "(ft. A, B)" (artist separators apply there too). */
  titleSeparators: string[];
  /** Names never split, matched case-insensitively, e.g. "Tyler, The Creator". */
  artistExceptions: string[];
  /** Separators splitting a genre tag like "Rock; Pop" into several genres. */
  genreSeparators: string[];
  /** Genres never split, matched case-insensitively, e.g. "Drum, Bass". */
  genreExceptions: string[];
  /** Title tags that mark a featured artist, e.g. "ft." matches "(ft. Name)". */
  titleFeatTags: string[];
  /** Hide the "(ft. Name)" text in song titles (the extra artist is still credited). */
  hideFeatInTitle: boolean;
  /** Click-and-drag picks text up Spotify-style; off, text selects normally. */
  dragText: boolean;
  /** Save fetched lyrics on this computer and reuse them. */
  cacheLyrics: boolean;
  /** Follow the song line by line when timed lyrics exist. */
  syncedLyrics: boolean;
  /** RIAA-style Gold/Platinum/Diamond badges on songs and albums you play a lot. */
  certifications: boolean;
  /** Stricter song thresholds (50 / 100 / 200 / 1,000 plays instead of 25 / 50 / 100 / 500). */
  certAccurate: boolean;
  /** Unlocked by pressing the logo at the bottom of Settings five times; shows developer tools. */
  developerMode: boolean;
  /** Look for a new version on GitHub at launch and every few hours. */
  autoUpdateCheck: boolean;
  /** Time window shown in Your Charts. */
  chartRange: ChartRange;
  /** Playback speed multiplier, 0.5–2 (pitch changes with it). */
  playbackSpeed: number;
  /** Previous restarts the song if it has played longer than this many seconds; 0 always goes back. */
  prevRestartSeconds: number;
  /** Seconds of a song that must be heard before it counts in history and Charts. */
  listenThresholdSeconds: number;
  /** Percent the volume shortcuts (Ctrl + ↑ / ↓) and scroll change the volume by. */
  volumeStep: number;
  /** Seconds the arrow keys skip; J / L skip twice as far. */
  seekStepSeconds: number;
  /** Restore shuffle and repeat when the app starts. */
  rememberModes: boolean;
  /** Even out loudness differences between and within songs. */
  normalizeAudio: boolean;
  /** Mix left and right together so both ears hear the same thing. */
  monoAudio: boolean;
  eqEnabled: boolean;
  /** Equalizer gain in dB for each band in `EQ_BANDS`. */
  eqBands: number[];
  shuffle: boolean;
  repeat: "off" | "all" | "one";
}

export const DEFAULT_SETTINGS: AppSettings = {
  theme: "gemstone",
  gemstoneMode: "dark",
  classicMode: "light",
  closeBehavior: "whilePlaying",
  miniEnabled: true,
  miniOnClose: true,
  miniOnBlur: false,
  miniOnMinimize: true,
  miniOnlyWhenPlaying: true,
  miniAutoHide: true,
  miniAlwaysOnTop: true,
  gapless: false,
  crossfadeSeconds: 0,
  crossfadeSkipAlbum: true,
  artistLayout: "circle",
  artistSameImage: true,
  artistSeparateReset: false,
  deezerAvatars: false,
  artistSeparators: [";"],
  titleSeparators: [","],
  artistExceptions: ["Tyler, The Creator"],
  genreSeparators: [",", ";"],
  genreExceptions: [],
  titleFeatTags: ["ft.", "feat."],
  hideFeatInTitle: false,
  dragText: true,
  cacheLyrics: false,
  syncedLyrics: true,
  certifications: true,
  certAccurate: false,
  developerMode: false,
  autoUpdateCheck: true,
  chartRange: "month",
  playbackSpeed: 1,
  prevRestartSeconds: 3,
  listenThresholdSeconds: 30,
  volumeStep: 5,
  seekStepSeconds: 5,
  rememberModes: true,
  normalizeAudio: false,
  monoAudio: false,
  eqEnabled: false,
  eqBands: EQ_FLAT,
  shuffle: false,
  repeat: "off",
};

const num = (raw: string | undefined, fallback: number, min: number, max: number): number => {
  const v = Number(raw ?? NaN);
  return Number.isFinite(v) ? Math.min(Math.max(v, min), max) : fallback;
};

const parseList = (raw: string | undefined, fallback: string[]): string[] => {
  if (raw === undefined) return fallback;
  try {
    const v: unknown = JSON.parse(raw);
    return Array.isArray(v) && v.every((x) => typeof x === "string") ? (v as string[]) : fallback;
  } catch {
    return fallback;
  }
};

const parseBands = (raw: string | undefined): number[] => {
  const v: unknown = raw === undefined ? null : (() => { try { return JSON.parse(raw); } catch { return null; } })();
  if (!Array.isArray(v)) return EQ_FLAT;
  return EQ_BANDS.map((_, i) => {
    const g = Number(v[i]);
    return Number.isFinite(g) ? Math.min(Math.max(g, -EQ_RANGE), EQ_RANGE) : 0;
  });
};

function fromRaw(raw: Record<string, string>): AppSettings {
  return {
    theme: raw.theme === "classic" ? "classic" : "gemstone",
    gemstoneMode: raw.gemstoneMode === "light" ? "light" : "dark",
    classicMode: raw.classicMode === "dark" ? "dark" : "light",
    closeBehavior: (["whilePlaying", "always", "quit"] as const).find((c) => c === raw.closeBehavior) ?? "whilePlaying",
    miniEnabled: raw.miniEnabled !== "false",
    miniOnClose: raw.miniOnClose !== "false",
    miniOnBlur: raw.miniOnBlur === "true",
    miniOnMinimize: raw.miniOnMinimize !== "false",
    miniOnlyWhenPlaying: raw.miniOnlyWhenPlaying !== "false",
    miniAutoHide: raw.miniAutoHide !== "false",
    miniAlwaysOnTop: raw.miniAlwaysOnTop !== "false",
    gapless: raw.gapless === "true",
    crossfadeSeconds: Math.round(num(raw.crossfadeSeconds, 0, 0, 12)),
    crossfadeSkipAlbum: raw.crossfadeSkipAlbum !== "false",
    artistLayout: raw.artistLayout === "banner" ? "banner" : "circle",
    artistSameImage: raw.artistSameImage !== "false",
    artistSeparateReset: raw.artistSeparateReset === "true",
    deezerAvatars: raw.deezerAvatars === "true",
    artistSeparators: parseList(raw.artistSeparators, DEFAULT_SETTINGS.artistSeparators),
    titleSeparators: parseList(raw.titleSeparators, DEFAULT_SETTINGS.titleSeparators),
    artistExceptions: parseList(raw.artistExceptions, DEFAULT_SETTINGS.artistExceptions),
    genreSeparators: parseList(raw.genreSeparators, DEFAULT_SETTINGS.genreSeparators),
    genreExceptions: parseList(raw.genreExceptions, DEFAULT_SETTINGS.genreExceptions),
    titleFeatTags: parseList(raw.titleFeatTags, DEFAULT_SETTINGS.titleFeatTags),
    hideFeatInTitle: raw.hideFeatInTitle === "true",
    dragText: raw.dragText !== "false",
    cacheLyrics: raw.cacheLyrics === "true",
    syncedLyrics: raw.syncedLyrics !== "false",
    certifications: raw.certifications !== "false",
    certAccurate: raw.certAccurate === "true",
    developerMode: raw.developerMode === "true",
    autoUpdateCheck: raw.autoUpdateCheck !== "false",
    playbackSpeed: num(raw.playbackSpeed, 1, 0.5, 2),
    prevRestartSeconds: Math.round(num(raw.prevRestartSeconds, 3, 0, 60)),
    listenThresholdSeconds: Math.round(num(raw.listenThresholdSeconds, 30, 1, 240)),
    volumeStep: Math.round(num(raw.volumeStep, 5, 1, 25)),
    seekStepSeconds: Math.round(num(raw.seekStepSeconds, 5, 1, 60)),
    rememberModes: raw.rememberModes !== "false",
    normalizeAudio: raw.normalizeAudio === "true",
    monoAudio: raw.monoAudio === "true",
    eqEnabled: raw.eqEnabled === "true",
    eqBands: parseBands(raw.eqBands),
    shuffle: raw.shuffle === "true",
    repeat: (["off", "all", "one"] as const).find((r) => r === raw.repeat) ?? "off",
    chartRange: (["week", "month", "year", "all"] as const).find((r) => r === raw.chartRange) ?? "month",
  };
}

const serialize = (value: AppSettings[keyof AppSettings]): string =>
  typeof value === "string" ? value : JSON.stringify(value);

/**
 * Splits `text` on every non-empty separator, trimming and dropping empty parts. Names in
 * `exceptions` (case-insensitive) are kept whole. Mirrors the backend (db/artists.rs).
 */
export function splitList(text: string, separators: string[], exceptions: string[] = []): string[] {
  const seps = separators.filter(Boolean);
  const splitPlain = (t: string) => seps.reduce<string[]>((parts, sep) => parts.flatMap((p) => p.split(sep)), [t]);
  const escaped = exceptions
    .map((e) => e.trim())
    .filter(Boolean)
    .sort((a, b) => b.length - a.length)
    .map((e) => e.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  const parts: string[] = [];
  const append = (pieces: string[]) =>
    pieces.forEach((p, i) => (i === 0 && parts.length > 0 ? (parts[parts.length - 1] += p) : parts.push(p)));
  if (escaped.length === 0) {
    append(splitPlain(text));
  } else {
    const re = new RegExp(escaped.join("|"), "giu");
    let pos = 0;
    for (const m of text.matchAll(re)) {
      append(splitPlain(text.slice(pos, m.index)));
      append([m[0]]);
      pos = m.index + m[0].length;
    }
    append(splitPlain(text.slice(pos)));
  }
  const out = parts.map((p) => p.trim()).filter(Boolean);
  return out.length > 0 ? out : [text];
}

/** The individual genres in a genre tag, split on the user's genre separators and exceptions. */
export function splitGenres(tag: string | null | undefined, s: AppSettings): string[] {
  if (!tag) return [];
  const seen = new Set<string>();
  return splitList(tag, s.genreSeparators, s.genreExceptions).filter((g) => {
    const k = g.toLowerCase();
    return seen.has(k) ? false : (seen.add(k), true);
  });
}

/**
 * Removes "(ft. Name)" / "[feat. Name]" style groups from a title. Mirrors the backend's matching
 * (db/artists.rs): a bracket group starting with one of `tags`, case-insensitive; tags ending in a
 * letter (e.g. "with") must be followed by whitespace.
 */
export function stripFeatTags(title: string, tags: string[]): string {
  const active = tags.map((t) => t.trim().toLowerCase()).filter(Boolean);
  if (active.length === 0) return title;
  const isFeat = (inner: string) => {
    const t = inner.trimStart().toLowerCase();
    return active.some((tag) => {
      if (!t.startsWith(tag)) return false;
      const wordTag = /[\p{L}\p{N}]$/u.test(tag);
      return !wordTag || /^\s/.test(t.slice(tag.length));
    });
  };
  const out = title.replace(/\s*(\([^)]*\)|\[[^\]]*\])/g, (whole, group: string) =>
    isFeat(group.slice(1, -1)) ? "" : whole,
  );
  return out.trim() || title;
}

interface Ctx {
  settings: AppSettings;
  /** Optimistically updates one setting and persists it; reverts on failure. */
  update: <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => Promise<void>;
}

const SettingsContext = createContext<Ctx | null>(null);

export function SettingsProvider({ children }: { children: ReactNode }) {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);

  useEffect(() => {
    const load = () =>
      getSettings()
        .then((raw) => setSettings(fromRaw(raw)))
        .catch(() => {});
    void load();
    // Other windows (the mini player) change settings too.
    const unlisten = listen("settings-changed", () => void load());
    return () => {
      void unlisten.then((off) => off());
    };
  }, []);

  const mode = settings[modeKey(settings.theme)];
  useEffect(() => applyTheme(settings.theme, mode), [settings.theme, mode]);

  const update = useCallback<Ctx["update"]>(async (key, value) => {
    let previous: AppSettings[typeof key] | undefined;
    setSettings((s) => {
      previous = s[key];
      return { ...s, [key]: value };
    });
    try {
      await setSetting(key, serialize(value));
    } catch (e) {
      setSettings((s) => ({ ...s, [key]: previous as AppSettings[typeof key] }));
      throw e;
    }
  }, []);

  const ctx = useMemo(() => ({ settings, update }), [settings, update]);
  return <SettingsContext.Provider value={ctx}>{children}</SettingsContext.Provider>;
}

export function useSettings(): Ctx {
  const ctx = useContext(SettingsContext);
  if (!ctx) throw new Error("useSettings must be used inside SettingsProvider");
  return ctx;
}

/** Title as it should be shown: featured-artist text is hidden when that setting is on. */
export function useDisplayTitle(): (title: string) => string {
  const { hideFeatInTitle, titleFeatTags } = useSettings().settings;
  return useCallback(
    (title: string) => (hideFeatInTitle ? stripFeatTags(title, titleFeatTags) : title),
    [hideFeatInTitle, titleFeatTags],
  );
}
