import { useEffect, useRef, useState } from "react";
import { clearLyricsCache, getLyricsCacheCount, type LibraryStats } from "../lib/api";
import { EQ_BANDS, EQ_PRESETS, EQ_RANGE, bandLabel, presetOf } from "../lib/eq";
import Slider from "../components/Slider";
import { useUpdates } from "../lib/updates";
import logo from "../assets/CallaTuneLogo.png";
import { THEMES, modeKey, useSettings, type ThemeMode, type ArtistLayout, type CloseBehavior, type AppSettings } from "../lib/settings";

interface Props {
  stats: LibraryStats | null;
  folderCount: number;
  /** Wipes the library; rejects with a message on failure. */
  onClear: () => Promise<void>;
}

export default function Settings({ stats, folderCount, onClear }: Props) {
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<"general" | "themes">("general");
  const [devNotice, setDevNotice] = useState<string | null>(null);
  const empty = (stats?.tracks ?? 0) === 0 && folderCount === 0;

  const clear = async () => {
    setBusy(true);
    setError(null);
    try {
      await onClear();
      setConfirming(false);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="max-w-3xl px-6 pb-8 pt-2">
      <h2 className="mb-4 text-3xl font-extrabold">Settings</h2>

      <div role="tablist" className="mb-6 flex gap-1 border-b border-neutral-700">
        {([["general", "General"], ["themes", "Themes"]] as const).map(([id, label]) => (
          <button
            key={id}
            role="tab"
            aria-selected={tab === id}
            onClick={() => setTab(id)}
            className={`settings-tab -mb-px border-b-2 px-4 py-2 text-sm font-bold transition-colors ${
              tab === id ? "border-green-500 text-white" : "border-transparent text-neutral-400 hover:text-white"
            }`}
          >
            {label}
          </button>
        ))}
      </div>

      {tab === "themes" && <ThemesCard />}

      {tab === "general" && <><div className="mb-6 space-y-6">
        <PlaybackCard />
        <WindowCard />
        <SoundCard />
        <LyricsCard />
        <CertificationsCard />
        <TextCard />
        <ArtistPagesCard />
        <ArtistSeparatorsCard />
        <GenreSeparatorsCard />
        <TitleTagsCard />
        <UpdatesCard />
      </div>

      <section className="rounded-lg border border-red-900/60 bg-neutral-900/60 p-5">
        <h3 className="text-lg font-bold">Remove all songs and folders</h3>
        <p className="mt-1 text-sm text-neutral-400">
          Clears your library: every folder, song and artist, your listening history and Charts stats, and cached
          artwork and lyrics. Playlists are kept but become empty. Your music files on disk are not touched.
        </p>
        {stats && (
          <p className="mt-2 text-sm text-neutral-300">
            Currently {stats.tracks} song{stats.tracks === 1 ? "" : "s"}, {stats.artists} artist
            {stats.artists === 1 ? "" : "s"}, {folderCount} folder{folderCount === 1 ? "" : "s"}.
          </p>
        )}
        <button
          onClick={() => setConfirming(true)}
          disabled={empty}
          className="mt-4 rounded-full bg-red-600 px-5 py-2 text-sm font-bold text-white transition-colors hover:bg-red-500 disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-red-600"
        >
          Remove all songs and folders
        </button>
        {empty && <p className="mt-2 text-xs text-neutral-500">Your library is already empty.</p>}
      </section></>}

      <DeveloperFooter onNotice={setDevNotice} />

      {devNotice && <NoticeDialog message={devNotice} onClose={() => setDevNotice(null)} />}

      {confirming && (
        <ConfirmDialog
          busy={busy}
          error={error}
          onCancel={() => {
            setConfirming(false);
            setError(null);
          }}
          onConfirm={() => void clear()}
        />
      )}
    </div>
  );
}

function ThemesCard() {
  const { settings, update } = useSettings();
  const [expanded, setExpanded] = useState<string | null>(null);
  return (
    <section className={CARD}>
      <h3 className="text-lg font-bold">Theme</h3>
      <p className="mt-1 text-sm text-neutral-400">
        You can also switch themes by clicking the CallaTune name at the top of the sidebar. Open a theme's arrow to pick
        its dark or light mode.
      </p>
      <div className="mt-4 space-y-2">
        {THEMES.map((t) => {
          const current = settings.theme === t.id;
          const open = expanded === t.id;
          const mode = settings[modeKey(t.id)];
          return (
            <div
              key={t.id}
              className={`rounded-md border ${current ? "border-green-500" : "border-neutral-700 hover:border-neutral-500"}`}
            >
              <div className="flex items-start gap-3 p-3 text-sm">
                <label className="flex flex-1 cursor-pointer items-start gap-3">
                  <input
                    type="radio"
                    name="theme"
                    checked={current}
                    onChange={() => void update("theme", t.id)}
                    className="mt-0.5 h-4 w-4 accent-green-500"
                  />
                  <span>
                    <span className="font-bold">{t.name}</span>
                    {current && <span className="text-neutral-400"> (Current theme)</span>}
                    <span className="block text-xs text-neutral-400">{t.blurb}</span>
                  </span>
                </label>
                <button
                  onClick={() => setExpanded(open ? null : t.id)}
                  aria-expanded={open}
                  aria-label={`${t.name} modes`}
                  title="Dark / light mode"
                  className="flex h-6 w-6 shrink-0 items-center justify-center text-neutral-400 hover:text-white"
                >
                  <svg viewBox="0 0 24 24" className={`h-5 w-5 fill-current transition-transform ${open ? "rotate-180" : ""}`}>
                    <path d="M7 10l5 5 5-5z" />
                  </svg>
                </button>
              </div>
              {open && (
                <div className="space-y-1 border-t border-neutral-800 px-3 py-2 pl-10 text-sm">
                  {(["dark", "light"] as ThemeMode[]).map((m) => (
                    <label key={m} className="flex cursor-pointer items-center gap-3">
                      <input
                        type="radio"
                        name={`mode-${t.id}`}
                        checked={mode === m}
                        onChange={() => {
                          void update(modeKey(t.id), m);
                          void update("theme", t.id);
                        }}
                        className="h-4 w-4 accent-green-500"
                      />
                      <span>
                        {m === "dark" ? "Dark mode" : "Light mode"}
                        {current && mode === m && <span className="text-neutral-400"> (Current)</span>}
                      </span>
                    </label>
                  ))}
                </div>
              )}
            </div>
          );
        })}
      </div>
    </section>
  );
}

const CARD = "rounded-lg border border-neutral-800 bg-neutral-900/60 p-5";

type FlagKey = {
  [K in keyof AppSettings]: AppSettings[K] extends boolean ? K : never;
}[keyof AppSettings];

function Flag({ k, title, hint, disabled }: { k: FlagKey; title: string; hint: string; disabled?: boolean }) {
  const { settings, update } = useSettings();
  return (
    <label className={`mt-3 flex items-start gap-3 text-sm ${disabled ? "opacity-40" : "cursor-pointer"}`}>
      <input
        type="checkbox"
        checked={settings[k]}
        disabled={disabled}
        onChange={(e) => void update(k, e.target.checked)}
        className="mt-0.5 h-4 w-4 accent-green-500"
      />
      <span>
        {title}
        <span className="block text-xs text-neutral-400">{hint}</span>
      </span>
    </label>
  );
}

function WindowCard() {
  const { settings, update } = useSettings();
  const on = settings.miniEnabled;
  return (
    <section className={CARD}>
      <h3 className="text-lg font-bold">Window &amp; mini player</h3>
      <SettingRow
        title="When I close the window"
        hint="Staying in the background keeps the music going; use the tray icon to bring the app back or quit."
      >
        <select
          value={settings.closeBehavior}
          onChange={(e) => void update("closeBehavior", e.target.value as CloseBehavior)}
          className={SELECT}
        >
          <option value="whilePlaying">Keep playing in the background (quit if nothing plays)</option>
          <option value="always">Always run in the background</option>
          <option value="quit">Quit the app completely</option>
        </select>
      </SettingRow>

      <div className="mt-5 border-t border-neutral-800 pt-1">
        <Flag
          k="miniEnabled"
          title="Enable the mini player"
          hint="A small always-on-top window with the cover, song info and playback controls. Turn off to disable it everywhere, including the tray menu."
        />
        <div className="ml-7">
          <p className="mt-4 text-xs font-bold uppercase tracking-wide text-neutral-500">Open automatically</p>
          <Flag k="miniOnClose" disabled={!on} title="When I close the window" hint="Only applies when the app keeps running in the background." />
          <Flag k="miniOnMinimize" disabled={!on} title="When I minimize the app" hint="" />
          <Flag k="miniOnBlur" disabled={!on} title="When I click away from the app" hint="Whenever CallaTune loses focus, e.g. you switch to another window." />
          <Flag
            k="miniOnlyWhenPlaying"
            disabled={!on}
            title="Only while a song is playing"
            hint="Off: the automatic triggers above open it even when nothing is playing."
          />
          <p className="mt-4 text-xs font-bold uppercase tracking-wide text-neutral-500">Behavior</p>
          <Flag k="miniAutoHide" disabled={!on} title="Hide when I return to the app" hint="Off: it stays open until you hide it with its × button." />
          <Flag k="miniAlwaysOnTop" disabled={!on} title="Keep above other windows" hint="" />
          <p className="mt-4 text-xs text-neutral-500">
            To open it yourself, use the mini player button next to the volume, or the tray icon menu. Opening it by hand
            sends the main window to the background.
          </p>
        </div>
      </div>
    </section>
  );
}

function PlaybackCard() {
  const { settings, update } = useSettings();
  return (
    <section className={CARD}>
      <h3 className="text-lg font-bold">Playback</h3>
      <label className="mt-3 flex cursor-pointer items-start gap-3 text-sm">
        <input
          type="checkbox"
          checked={settings.gapless}
          onChange={(e) => void update("gapless", e.target.checked)}
          className="mt-0.5 h-4 w-4 accent-green-500"
        />
        <span>
          Gapless playback
          <span className="block text-xs text-neutral-400">
            Load the next song early so it starts the moment the current one ends. Silence that is part of a file
            itself still plays.
          </span>
        </span>
      </label>
      <SettingRow
        title="Crossfade songs"
        hint="Smoothly fade out the end of a song while the next one fades in. Takes the place of gapless playback between songs."
        value={settings.crossfadeSeconds === 0 ? "Off" : `${settings.crossfadeSeconds}s`}
      >
        <Slider
          label="Crossfade"
          value={settings.crossfadeSeconds}
          max={12}
          step={1}
          className="w-40"
          format={(v) => (Math.round(v) === 0 ? "Off" : `${Math.round(v)} s`)}
          onCommit={(v) => void update("crossfadeSeconds", Math.round(v))}
        />
      </SettingRow>
      <label className={`mt-3 flex items-start gap-3 text-sm ${settings.crossfadeSeconds === 0 ? "opacity-50" : "cursor-pointer"}`}>
        <input
          type="checkbox"
          disabled={settings.crossfadeSeconds === 0}
          checked={settings.crossfadeSkipAlbum}
          onChange={(e) => void update("crossfadeSkipAlbum", e.target.checked)}
          className="mt-0.5 h-4 w-4 accent-green-500"
        />
        <span>
          Don't crossfade songs on the same album
          <span className="block text-xs text-neutral-400">
            Songs that follow each other on an album play straight through, like on the record.
          </span>
        </span>
      </label>
      <label className="mt-3 flex cursor-pointer items-start gap-3 text-sm">
        <input
          type="checkbox"
          checked={settings.rememberModes}
          onChange={(e) => void update("rememberModes", e.target.checked)}
          className="mt-0.5 h-4 w-4 accent-green-500"
        />
        <span>
          Remember shuffle and repeat
          <span className="block text-xs text-neutral-400">
            Start the app with shuffle and repeat set the way you left them. Volume is always remembered.
          </span>
        </span>
      </label>

      <SettingRow
        title="Playback speed"
        hint="Speeds up or slows down every song. Pitch changes with it."
        value={`${settings.playbackSpeed}×`}
      >
        <select
          value={settings.playbackSpeed}
          onChange={(e) => void update("playbackSpeed", Number(e.target.value))}
          className={SELECT}
        >
          {[0.5, 0.75, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2].map((v) => (
            <option key={v} value={v}>
              {v === 1 ? "Normal (1×)" : `${v}×`}
            </option>
          ))}
        </select>
      </SettingRow>

      <SettingRow
        title="Previous button"
        hint="After this many seconds into a song, Previous restarts it instead of going back. 0 always goes to the previous song."
      >
        <NumberField
          value={settings.prevRestartSeconds}
          min={0}
          max={60}
          suffix="s"
          onCommit={(v) => void update("prevRestartSeconds", v)}
        />
      </SettingRow>

      <SettingRow
        title="Count a play after"
        hint="How long you must listen before a song is added to your history and Charts (or half the song, if it's shorter)."
      >
        <NumberField
          value={settings.listenThresholdSeconds}
          min={1}
          max={240}
          suffix="s"
          onCommit={(v) => void update("listenThresholdSeconds", v)}
        />
      </SettingRow>

      <SettingRow title="Volume step" hint="How much Ctrl + ↑ / ↓, the volume slider's arrow keys and scrolling over it change the volume.">
        <NumberField
          value={settings.volumeStep}
          min={1}
          max={25}
          suffix="%"
          onCommit={(v) => void update("volumeStep", v)}
        />
      </SettingRow>

      <SettingRow title="Skip length" hint="How far ← / → skip. J / L skip twice as far.">
        <NumberField
          value={settings.seekStepSeconds}
          min={1}
          max={60}
          suffix="s"
          onCommit={(v) => void update("seekStepSeconds", v)}
        />
      </SettingRow>
    </section>
  );
}

const SELECT = "rounded-md border border-neutral-700 bg-neutral-800 px-2 py-1 text-sm outline-none focus:border-green-500";

function SettingRow({
  title,
  hint,
  value,
  children,
}: {
  title: string;
  hint: string;
  value?: string;
  children: React.ReactNode;
}) {
  return (
    <div className="mt-4 flex items-center justify-between gap-6 text-sm">
      <div>
        {title}
        {value && <span className="ml-2 text-xs text-neutral-500">{value}</span>}
        <span className="block text-xs text-neutral-400">{hint}</span>
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}

/** Whole-number input that saves on blur / Enter and snaps back into range. */
function NumberField({
  value,
  min,
  max,
  suffix,
  onCommit,
}: {
  value: number;
  min: number;
  max: number;
  suffix: string;
  onCommit: (v: number) => void;
}) {
  const [text, setText] = useState(String(value));
  useEffect(() => setText(String(value)), [value]);
  const commit = () => {
    const n = Math.round(Number(text));
    const v = Number.isFinite(n) && text.trim() !== "" ? Math.min(Math.max(n, min), max) : value;
    setText(String(v));
    if (v !== value) onCommit(v);
  };
  return (
    <span className="flex items-center gap-1.5">
      <input
        type="number"
        min={min}
        max={max}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
        className="w-16 rounded-md border border-neutral-700 bg-neutral-800 px-2 py-1 text-right text-sm outline-none focus:border-green-500"
      />
      <span className="text-xs text-neutral-400">{suffix}</span>
    </span>
  );
}

function SoundCard() {
  const { settings, update } = useSettings();
  const { eqBands, eqEnabled } = settings;
  // Dragging a band only previews locally; the value is saved when the thumb is released.
  const [draft, setDraft] = useState(eqBands);
  useEffect(() => setDraft(eqBands), [eqBands]);
  const preset = presetOf(draft);
  const commit = (bands: number[]) => {
    setDraft(bands);
    void update("eqBands", bands);
  };

  return (
    <section className={CARD}>
      <h3 className="text-lg font-bold">Sound</h3>
      <label className="mt-3 flex cursor-pointer items-start gap-3 text-sm">
        <input
          type="checkbox"
          checked={settings.normalizeAudio}
          onChange={(e) => void update("normalizeAudio", e.target.checked)}
          className="mt-0.5 h-4 w-4 accent-green-500"
        />
        <span>
          Normalize audio
          <span className="block text-xs text-neutral-400">
            Evens out loudness so loud songs don't blast and quiet ones don't disappear. It adjusts gradually as a
            song plays, and keeps peaks from clipping.
          </span>
        </span>
      </label>
      <label className="mt-3 flex cursor-pointer items-start gap-3 text-sm">
        <input
          type="checkbox"
          checked={settings.monoAudio}
          onChange={(e) => void update("monoAudio", e.target.checked)}
          className="mt-0.5 h-4 w-4 accent-green-500"
        />
        <span>
          Mono audio
          <span className="block text-xs text-neutral-400">
            Plays left and right together in both ears, useful with one earbud or hearing in one ear.
          </span>
        </span>
      </label>

      <div className="mt-5 flex flex-wrap items-center justify-between gap-3">
        <label className="flex cursor-pointer items-center gap-3 text-sm font-bold">
          <input
            type="checkbox"
            checked={eqEnabled}
            onChange={(e) => void update("eqEnabled", e.target.checked)}
            className="h-4 w-4 accent-green-500"
          />
          Equalizer
        </label>
        <div className="flex items-center gap-2">
          <select
            value={preset ?? ""}
            onChange={(e) => e.target.value && commit([...EQ_PRESETS[e.target.value]])}
            className={SELECT}
            aria-label="Equalizer preset"
          >
            {preset === null && <option value="">Custom</option>}
            {Object.keys(EQ_PRESETS).map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </select>
          <button
            onClick={() => commit([...EQ_PRESETS.Flat])}
            disabled={preset === "Flat"}
            className="rounded-full border border-neutral-600 px-3 py-1 text-xs font-bold enabled:hover:border-white disabled:cursor-not-allowed disabled:opacity-40"
          >
            Reset
          </button>
        </div>
      </div>

      <div className={`mt-4 flex justify-between gap-1 ${eqEnabled ? "" : "opacity-40"}`}>
        {EQ_BANDS.map((hz, i) => (
          <div key={hz} className="flex flex-1 flex-col items-center gap-2">
            <span className="w-10 text-center text-[11px] tabular-nums text-neutral-400">
              {draft[i] > 0 ? "+" : ""}
              {draft[i]} dB
            </span>
            <input
              type="range"
              min={-EQ_RANGE}
              max={EQ_RANGE}
              step={0.5}
              value={draft[i]}
              aria-label={`${bandLabel(hz)} Hz`}
              onChange={(e) => setDraft(draft.map((g, j) => (j === i ? Number(e.target.value) : g)))}
              onPointerUp={() => commit(draft)}
              onKeyUp={() => commit(draft)}
              onDoubleClick={() => commit(draft.map((g, j) => (j === i ? 0 : g)))}
              style={{ writingMode: "vertical-lr", direction: "rtl" }}
              className="h-32 w-4 cursor-pointer accent-green-500"
            />
            <span className="text-xs text-neutral-400">{bandLabel(hz)}</span>
          </div>
        ))}
      </div>
      <p className="mt-3 text-xs text-neutral-500">
        Double-click a band to zero it. Boosted bands lower the overall volume a little so they don't distort.
      </p>
    </section>
  );
}

function LyricsCard() {
  const { settings, update } = useSettings();
  const [saved, setSaved] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getLyricsCacheCount()
      .then(setSaved)
      .catch((e) => setError(String(e)));
  }, []);

  const clear = async () => {
    setError(null);
    try {
      await clearLyricsCache();
      setSaved(0);
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <section className={CARD}>
      <h3 className="text-lg font-bold">Lyrics</h3>
      <p className="mt-1 text-sm text-neutral-400">
        Lyrics come from LRCLIB. While the lyrics page is open, the playing song's title, artist, album and length
        are sent to it.
      </p>
      <label className="mt-3 flex cursor-pointer items-start gap-3 text-sm">
        <input
          type="checkbox"
          checked={settings.syncedLyrics}
          onChange={(e) => void update("syncedLyrics", e.target.checked)}
          className="mt-0.5 h-4 w-4 accent-green-500"
        />
        <span>
          Synced lyrics
          <span className="block text-xs text-neutral-400">
            Highlight and scroll to the line being sung, and click a line to jump there. Songs without timing show
            plain text.
          </span>
        </span>
      </label>
      <label className="mt-3 flex cursor-pointer items-start gap-3 text-sm">
        <input
          type="checkbox"
          checked={settings.cacheLyrics}
          onChange={(e) => void update("cacheLyrics", e.target.checked)}
          className="mt-0.5 h-4 w-4 accent-green-500"
        />
        <span>
          Cache lyrics
          <span className="block text-xs text-neutral-400">
            Save fetched lyrics on this computer, so they load instantly and work offline next time.
          </span>
        </span>
      </label>
      <button
        onClick={() => void clear()}
        disabled={!saved}
        className="mt-4 rounded-full border border-neutral-600 px-4 py-1.5 text-sm font-bold enabled:hover:border-white disabled:cursor-not-allowed disabled:opacity-40"
      >
        Delete saved lyrics
      </button>
      {saved !== null && (
        <span className="ml-3 text-xs text-neutral-400">
          {saved} song{saved === 1 ? "" : "s"} saved
        </span>
      )}
      {error && <p className="mt-2 text-xs text-red-400">{error}</p>}
    </section>
  );
}

function CertificationsCard() {
  const { settings, update } = useSettings();
  return (
    <section className={CARD}>
      <h3 className="text-lg font-bold">Certifications</h3>
      <label className="mt-3 flex cursor-pointer items-start gap-3 text-sm">
        <input
          type="checkbox"
          checked={settings.certifications}
          onChange={(e) => void update("certifications", e.target.checked)}
          className="mt-0.5 h-4 w-4 accent-green-500"
        />
        <span>
          RIAA-style certifications
          <span className="block text-xs text-neutral-400">
            Songs go Gold at 25 plays, Platinum at 50, Multi-Platinum at 100 and Diamond at 500. Albums go Gold at
            10 plays, Platinum at 50, Multi-Platinum at 100 and Diamond at 150, where an album play is every one of
            its songs heard once. Badges appear in Your Charts and on song and album pages, counted over all time.
          </span>
        </span>
      </label>
      <label
        className={`mt-4 flex items-start gap-3 text-sm ${settings.certifications ? "cursor-pointer" : "opacity-50"}`}
      >
        <input
          type="checkbox"
          checked={settings.certAccurate}
          disabled={!settings.certifications}
          onChange={(e) => void update("certAccurate", e.target.checked)}
          className="mt-0.5 h-4 w-4 accent-green-500"
        />
        <span>
          Accurate
          <span className="block text-xs text-neutral-400">
            Makes songs harder to certify: Gold at 50 plays, Platinum at 100, Multi-Platinum at 200 and Diamond at
            1,000. Albums are unchanged.
          </span>
        </span>
      </label>
    </section>
  );
}

function UpdatesCard() {
  const { settings, update } = useSettings();
  const { version, checking, status, checkNow, showExample } = useUpdates();
  return (
    <section className={CARD}>
      <h3 className="text-lg font-bold">Updates</h3>
      <p className="mt-1 text-sm text-neutral-400">{version ? `You have CallaTune ${version}.` : "CallaTune"}</p>
      <label className="mt-3 flex cursor-pointer items-start gap-3 text-sm">
        <input
          type="checkbox"
          checked={settings.autoUpdateCheck}
          onChange={(e) => void update("autoUpdateCheck", e.target.checked)}
          className="mt-0.5 h-4 w-4 accent-green-500"
        />
        <span>
          Check for updates automatically
          <span className="block text-xs text-neutral-400">
            Asks GitHub for a new version when CallaTune starts and every few hours. Nothing is installed until you
            choose to.
          </span>
        </span>
      </label>
      <div className="mt-4 flex flex-wrap items-center gap-3">
        <button
          onClick={() => void checkNow()}
          disabled={checking}
          className="rounded-full bg-white px-4 py-1.5 text-sm font-bold text-black hover:scale-105 disabled:opacity-40 disabled:hover:scale-100"
        >
          {checking ? "Checking…" : "Check for updates"}
        </button>
        {settings.developerMode && (
          <button
            onClick={showExample}
            className="rounded-full border border-neutral-700 px-4 py-1.5 text-sm font-bold hover:bg-white/10"
          >
            Preview update popup
          </button>
        )}
      </div>
      {status && (
        <p role="status" className="mt-3 text-sm text-neutral-300">
          {status}
        </p>
      )}
    </section>
  );
}

function TextCard() {
  const { settings, update } = useSettings();
  return (
    <section className={CARD}>
      <h3 className="text-lg font-bold">Text</h3>
      <label className="mt-3 flex cursor-pointer items-start gap-3 text-sm">
        <input
          type="checkbox"
          checked={settings.dragText}
          onChange={(e) => void update("dragText", e.target.checked)}
          className="mt-0.5 h-4 w-4 accent-green-500"
        />
        <span>
          Spotify-style text dragging
          <span className="block text-xs text-neutral-400">
            Clicking and dragging text picks it up as a label that follows your cursor. Turn this off to select text
            normally, then copy the selection.
          </span>
        </span>
      </label>
    </section>
  );
}

function ArtistPagesCard() {
  const { settings, update } = useSettings();
  const options: { value: ArtistLayout; label: string; hint: string }[] = [
    { value: "circle", label: "Circle avatar", hint: "Round profile picture next to the name." },
    { value: "banner", label: "Banner", hint: "Wide banner image with the name over it." },
  ];
  return (
    <section className={CARD}>
      <h3 className="text-lg font-bold">Artist pages</h3>
      <p className="mt-1 text-sm text-neutral-400">Choose how an artist's page header looks.</p>
      <div className="mt-3 flex flex-col gap-2 sm:flex-row">
        {options.map((o) => (
          <button
            key={o.value}
            onClick={() => void update("artistLayout", o.value)}
            aria-pressed={settings.artistLayout === o.value}
            className={`flex-1 rounded-lg border p-3 text-left transition-colors ${
              settings.artistLayout === o.value
                ? "border-green-500 bg-white/10"
                : "border-neutral-700 hover:bg-white/5"
            }`}
          >
            <div className="text-sm font-bold">{o.label}</div>
            <div className="text-xs text-neutral-400">{o.hint}</div>
          </button>
        ))}
      </div>
      <label className="mt-4 flex cursor-pointer items-start gap-3 text-sm">
        <input
          type="checkbox"
          checked={settings.deezerAvatars}
          onChange={(e) => void update("deezerAvatars", e.target.checked)}
          className="mt-0.5 h-4 w-4 accent-green-500"
        />
        <span>
          Get artist pictures from Deezer
          <span className="block text-xs text-neutral-400">
            With the circle avatar selected, opening an artist's page fetches their picture and sends their name to
            Deezer. Fetched pictures also show in the banner layout. Pictures you upload take priority.
          </span>
        </span>
      </label>
      <label className="mt-3 flex cursor-pointer items-start gap-3 text-sm">
        <input
          type="checkbox"
          checked={settings.artistSameImage}
          onChange={(e) => void update("artistSameImage", e.target.checked)}
          className="mt-0.5 h-4 w-4 accent-green-500"
        />
        <span>
          Use the same image for the circle avatar and the banner
          <span className="block text-xs text-neutral-400">
            Turn this off to set a separate avatar and banner on each artist's page.
          </span>
        </span>
      </label>
      <label className="mt-3 flex cursor-pointer items-start gap-3 text-sm">
        <input
          type="checkbox"
          checked={settings.artistSeparateReset}
          onChange={(e) => void update("artistSeparateReset", e.target.checked)}
          className="mt-0.5 h-4 w-4 accent-green-500"
        />
        <span>
          Separate reset buttons for the avatar and the banner
          <span className="block text-xs text-neutral-400">
            Off: one “Reset to default” button resets both pictures.
          </span>
        </span>
      </label>
    </section>
  );
}

function ArtistSeparatorsCard() {
  const { settings, update } = useSettings();
  return (
    <section className={CARD}>
      <h3 className="text-lg font-bold">Artist separators</h3>
      <p className="mt-1 text-sm text-neutral-400">
        An artist tag like “A; B; C” is split into separate artists wherever one of these appears.
      </p>
      <ChipList
        label="separator"
        placeholder="e.g. /"
        values={settings.artistSeparators}
        onChange={(v) => update("artistSeparators", v)}
      />
      <h4 className="mt-5 text-sm font-bold">Exceptions</h4>
      <p className="mt-1 text-sm text-neutral-400">
        These names are never split, even if they contain a separator. Capitalization is ignored, so “Tyler, The
        Creator” and “Tyler, the Creator” both match.
      </p>
      <ChipList
        label="exception"
        placeholder="e.g. Earth, Wind & Fire"
        values={settings.artistExceptions}
        onChange={(v) => update("artistExceptions", v)}
      />
    </section>
  );
}

function GenreSeparatorsCard() {
  const { settings, update } = useSettings();
  return (
    <section className={CARD}>
      <h3 className="text-lg font-bold">Genre separators</h3>
      <p className="mt-1 text-sm text-neutral-400">
        A genre tag like “Rock; Pop, Indie” is split into separate genres wherever one of these appears.
      </p>
      <ChipList
        label="separator"
        placeholder="e.g. /"
        values={settings.genreSeparators}
        onChange={(v) => update("genreSeparators", v)}
      />
      <h4 className="mt-5 text-sm font-bold">Exceptions</h4>
      <p className="mt-1 text-sm text-neutral-400">
        These genres are never split, even if they contain a separator. Capitalization is ignored.
      </p>
      <ChipList
        label="exception"
        placeholder="e.g. Drum, Bass"
        values={settings.genreExceptions}
        onChange={(v) => update("genreExceptions", v)}
      />
    </section>
  );
}

function TitleTagsCard() {
  const { settings, update } = useSettings();
  return (
    <section className={CARD}>
      <h3 className="text-lg font-bold">Featured artists in titles</h3>
      <p className="mt-1 text-sm text-neutral-400">
        A title like “Song (ft. Name)” credits “Name” as an additional artist. These tags mark the featured name.
      </p>
      <ChipList
        label="title tag"
        placeholder="e.g. with"
        values={settings.titleFeatTags}
        onChange={(v) => update("titleFeatTags", v)}
      />
      <h4 className="mt-5 text-sm font-bold">Separators inside the title</h4>
      <p className="mt-1 text-sm text-neutral-400">
        “(ft. A, B)” credits A and B separately. Names in the title are split on these, plus your artist separators
        above. Remove the comma if you don't want that.
      </p>
      <ChipList
        label="title separator"
        placeholder="e.g. &"
        values={settings.titleSeparators}
        onChange={(v) => update("titleSeparators", v)}
      />
      <label className="mt-4 flex cursor-pointer items-center gap-3 text-sm">
        <input
          type="checkbox"
          checked={settings.hideFeatInTitle}
          onChange={(e) => void update("hideFeatInTitle", e.target.checked)}
          className="h-4 w-4 accent-green-500"
        />
        Hide the featured-artist text in song titles
      </label>
    </section>
  );
}

/** Editable list of short strings shown as removable chips. */
function ChipList({
  label,
  placeholder,
  values,
  onChange,
}: {
  label: string;
  placeholder: string;
  values: string[];
  onChange: (next: string[]) => Promise<void>;
}) {
  const [draft, setDraft] = useState("");
  const [error, setError] = useState<string | null>(null);

  const commit = async (next: string[]) => {
    setError(null);
    try {
      await onChange(next);
    } catch (e) {
      setError(String(e));
    }
  };

  const add = () => {
    const v = draft.trim();
    if (!v) return;
    if (values.some((x) => x.toLowerCase() === v.toLowerCase())) {
      setError(`“${v}” is already in the list.`);
      return;
    }
    setDraft("");
    void commit([...values, v]);
  };

  return (
    <div className="mt-3">
      <div className="flex flex-wrap gap-2">
        {values.length === 0 && <span className="text-sm text-neutral-500">None</span>}
        {values.map((v) => (
          <span key={v} className="flex items-center gap-1 rounded-full bg-neutral-800 py-1 pl-3 pr-1 text-sm">
            <span className="font-mono">{v}</span>
            <button
              onClick={() => void commit(values.filter((x) => x !== v))}
              aria-label={`Remove ${label} ${v}`}
              className="flex h-5 w-5 items-center justify-center rounded-full text-neutral-400 hover:bg-white/10 hover:text-white"
            >
              ×
            </button>
          </span>
        ))}
      </div>
      <div className="mt-3 flex gap-2">
        <input
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && add()}
          placeholder={placeholder}
          aria-label={`New ${label}`}
          className="w-48 rounded-md border border-neutral-700 bg-neutral-950 px-3 py-1.5 text-sm outline-none focus:border-neutral-400"
        />
        <button
          onClick={add}
          disabled={!draft.trim()}
          className="rounded-full bg-white px-4 py-1.5 text-sm font-bold text-black hover:scale-105 disabled:opacity-40 disabled:hover:scale-100"
        >
          Add
        </button>
      </div>
      {error && <p className="mt-2 text-xs text-red-400">{error}</p>}
    </div>
  );
}

/** The logo at the bottom of Settings: five quick presses toggle Developer Mode. */
function DeveloperFooter({ onNotice }: { onNotice: (message: string) => void }) {
  const { settings, update } = useSettings();
  const presses = useRef({ count: 0, timer: 0 });
  const on = settings.developerMode;

  const press = () => {
    const p = presses.current;
    window.clearTimeout(p.timer);
    p.count += 1;
    if (p.count < 5) {
      // Presses must follow each other; a pause starts the count over.
      p.timer = window.setTimeout(() => (p.count = 0), 2000);
      return;
    }
    p.count = 0;
    const next = !on;
    update("developerMode", next)
      .then(() =>
        onNotice(
          next
            ? "Developer Mode is now Enabled! Press the CallaTune Logo Five times to disable it."
            : "Developer Mode is now Disabled. Press the CallaTune Logo Five times to enable it.",
        ),
      )
      .catch(() => {});
  };

  return (
    <footer className="mt-10 flex flex-col items-center gap-2">
      <button onClick={press} aria-label="CallaTune" className="cursor-default select-none opacity-60">
        <img src={logo} alt="" draggable={false} className="cert-logo h-6" />
      </button>
      {on && <p className="text-xs text-neutral-500">Developer Mode is on</p>}
    </footer>
  );
}

function NoticeDialog({ message, onClose }: { message: string; onClose: () => void }) {
  const okRef = useRef<HTMLButtonElement>(null);
  useEffect(() => okRef.current?.focus(), []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div role="alertdialog" aria-modal="true" className="w-full max-w-md rounded-lg bg-neutral-800 p-6 shadow-2xl">
        <p className="text-sm text-neutral-200">{message}</p>
        <div className="mt-6 flex justify-end">
          <button
            ref={okRef}
            onClick={onClose}
            className="rounded-full bg-green-500 px-5 py-2 text-sm font-bold text-black hover:bg-green-400"
          >
            OK
          </button>
        </div>
      </div>
    </div>
  );
}

function ConfirmDialog({
  busy,
  error,
  onCancel,
  onConfirm,
}: {
  busy: boolean;
  error: string | null;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const cancelRef = useRef<HTMLButtonElement>(null);

  // Default focus on the safe choice (once, when the dialog opens).
  useEffect(() => cancelRef.current?.focus(), []);

  // Escape cancels, unless a removal is in flight.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && !busy && onCancel();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, onCancel]);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
      onMouseDown={(e) => e.target === e.currentTarget && !busy && onCancel()}
    >
      <div
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="confirm-title"
        aria-describedby="confirm-desc"
        className="w-full max-w-md rounded-lg bg-neutral-800 p-6 shadow-2xl"
      >
        <h3 id="confirm-title" className="text-xl font-bold">
          Are you sure?
        </h3>
        <p id="confirm-desc" className="mt-2 text-sm text-neutral-300">
          Are you sure you want to remove all songs and folders? This will also remove all artists and Charts stats.
          This can't be undone.
        </p>
        {error && <p className="mt-3 text-sm text-red-400">{error}</p>}
        <div className="mt-6 flex justify-end gap-3">
          <button
            ref={cancelRef}
            onClick={onCancel}
            disabled={busy}
            className="rounded-full px-5 py-2 text-sm font-bold text-white hover:bg-white/10 disabled:opacity-40"
          >
            No
          </button>
          <button
            onClick={onConfirm}
            disabled={busy}
            className="rounded-full bg-red-600 px-5 py-2 text-sm font-bold text-white hover:bg-red-500 disabled:opacity-60"
          >
            {busy ? "Removing…" : "Yes, remove everything"}
          </button>
        </div>
      </div>
    </div>
  );
}
