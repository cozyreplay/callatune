# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

CallaTune is a Spotify-style local desktop music player: Tauri v2 (Rust backend) + React 19 / TypeScript / Tailwind v4 frontend. `legacy/old.md` is the previous CLAUDE.md (original phase plan); it is historical, not authoritative.

## Commands

- `npm run tauri dev` — run the full app (starts Vite on :1420 via `beforeDevCommand`).
- `npm run tauri build` — production bundle (runs `npm run build` first).
- `npm run build` — `tsc && vite build`; use this (or `npx tsc --noEmit`) to type-check after frontend changes.
- `cargo check` inside `src-tauri/` — verify after any Rust change.
- There is no test suite or linter configured.

## Tauri v2 only

Use v2 APIs (`@tauri-apps/api/core`, `/event`, plugins, `src-tauri/capabilities/`). Never use v1 APIs (`tauri::api`, `allowlist`, `@tauri-apps/api/tauri`). New plugin permissions must be added to `src-tauri/capabilities/default.json`.

## Architecture

**Rust (`src-tauri/src/`)** — `commands/` stays thin and delegates to the other modules; all handlers must be registered in `tauri::generate_handler![]` in `lib.rs`.
- `audio/` — `rodio` lives on a dedicated thread owned by `AudioHandle` (`engine.rs`); commands only send `AudioCmd` messages over a channel and return. Queue/shuffle/repeat logic is in `queue.rs`. The engine pushes state to the frontend through events (`playback://state`, `playback://progress`, `queue://changed`, `playback://error`) — the frontend must not poll.
- `db/` — `Db` wraps a `rusqlite` connection in a `Mutex` (file `callatune.db` in the app data dir), shared as `Arc<Db>` Tauri managed state and also handed to the audio thread (for play history). Split by domain (library, artists, playlists, settings, artist_images, fileinfo). Rows are serialized to camelCase via serde. The `track_cols!` macro defines the shared SELECT column list for `Track` (table aliased `t`).
- `scanner/` — walks folders (`walkdir`), reads tags (`lofty`), extracts embedded art and writes resized thumbnails to the app cache dir (`image`).
- `media_controls/` — still a skeleton (OS media keys via `souvlaki` not wired up).

**Data model notes:** album identity is `(album, album_artist)`; tracks carry multiple artists (`track_artists` table, split on user-configured separators and names credited in titles) while `artist` is the raw tag text.

**Album art:** never send base64 over IPC. Thumbnails are files in the cache; the frontend turns paths into URLs with `convertFileSrc` (asset protocol, scoped to `$APPCACHE`/`$APPDATA` in `tauri.conf.json`; the CSP there must allow any new image/connect sources).

**Frontend (`src/`)**
- `lib/api.ts` is the single typed wrapper over `invoke`; its interfaces mirror the Rust serde structs, so change both sides together.
- No router library: `lib/nav.tsx` defines a `Route` union and a `NavProvider`; `App.tsx` (`Shell`) switches on the route to render a `views/*` component. Add a view by extending `Route`, `sectionOf`, and the switch in `App.tsx`.
- Global state is React context providers (`playback`, `playlists`, `settings`, `nav`) in `lib/`. `lib/playback.tsx` subscribes to the Rust playback events; the queue is id-only, resolved to tracks via a library lookup map.
- Library mutations emit a `library-updated` event so views reload (`lib/useLoad.ts`).
- Certifications (RIAA-style Gold/Platinum/Multi-Platinum/Diamond badges) are purely frontend, in `lib/certifications.tsx`: `certify()` maps all-time play counts to a tier and `CertBadge` renders the pill (used in `Song`, `Album`, `Charts`, and `AlbumCard`). Nothing is stored; tiers are derived from listen counts (`totalPlays` in charts ignores the chart range). Song thresholds are 25/50/100/500 plays (stricter "Accurate" mode: 50/100/200/1000); album thresholds are 10/50/100/150 in both modes, where album plays are whole-album equivalents (track plays ÷ track count). Multi-Platinum shows as "N× Platinum" (plays ÷ the Platinum threshold). Two settings control it: `certifications` (on by default) and `certAccurate` (off by default), edited in `CertificationsCard` in `views/Settings.tsx`. Changing thresholds means updating both `lib/certifications.tsx` and the description text in Settings.
- Developer Mode is a hidden, persisted `developerMode` setting (off by default, in `lib/settings.tsx`). It is toggled by pressing the logo in `DeveloperFooter` (`views/Settings.tsx`) five times within 2 s of each other, and shows a `NoticeDialog`. While on, `TrackContextMenu` shows "Inflate plays…" (via its `onInflate` prop), which opens `components/InflatePlaysDialog.tsx` (1–100,000). That calls `inflatePlays` in `lib/api.ts` → the `commands/library.rs` command → `Db::inflate_plays` in `db/mod.rs`, which inserts full-duration `play_history` rows in one transaction. Rows are indistinguishable from real listens. Gate any new dev-only feature on `settings.developerMode`.
- Lists over ~100 rows use `@tanstack/react-virtual` (`TrackTable`), using the shared scroll container from `lib/scroll.tsx`.

## Conventions

- Build incrementally; use real SQLite queries and real empty states rather than mock data.
- Listening history is logged in SQLite (play past a minimum threshold) and powers the Charts view.
- Dark-mode-first, Spotify-inspired UI: left sidebar, scrollable main view, persistent bottom Now Playing bar.
