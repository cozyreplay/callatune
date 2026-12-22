<p align="center">
  <img src="icon/CallaTuneLogo.png" alt="CallaTune logo" width="320" />
</p>

<h1 align="center">CallaTune</h1>

A fast, Spotify-style desktop music player for your **local** library. Built with Tauri v2 (Rust) and React 19 / TypeScript / Tailwind v4.

## Screenshots

![Home view with genre browsing and the Now Playing panel](screenshots/Screenshot%202026-12-07%20020357.png)

| Synced lyrics | Album library |
| :---: | :---: |
| ![Synced lyrics view](screenshots/Screenshot%202026-12-07%20020521.png) | ![Album grid in the library](screenshots/Screenshot%202026-12-07%20020608.png) |
| **Artist page** | **Artist page with banner** |
| ![Artist page with a circular avatar](screenshots/Screenshot%202026-12-07%20020739.png) | ![Artist page with a banner header](screenshots/Screenshot%202026-12-07%20021034.png) |
| **Album page** | **Song details** |
| ![Album page with its track list](screenshots/Screenshot%202026-12-07%20020457.png) | ![Song details page](screenshots/Screenshot%202026-12-07%20020410.png) |
| **Artist's popular songs** | **Classic light theme** |
| ![Artist page listing popular songs](screenshots/Screenshot%202026-12-07%20020433.png) | ![Theme settings in the Classic light theme](screenshots/Screenshot%202026-12-07%20020620.png) |

## Features

- Folder scanning with tag and embedded cover-art reading
- Gapless playback, crossfade, equalizer, queue, shuffle and repeat
- Playlists (with import/export), artist pages, listening charts and stats
- Synced lyrics (via [LRCLIB](https://lrclib.net)) and artist images (via [Deezer](https://developers.deezer.com/api))
- Mini player and global shortcuts
- Update checking with one-click install from GitHub releases
- RIAA-style certifications for songs and albums based on your listening (see below)

### Certifications

Songs and albums earn Gold, Platinum, Multi-Platinum and Diamond badges as your play counts grow. Badges appear on song pages, album pages and cards, and the Charts view.

| Tier           | Songs (Standard) | Songs (Accurate) | Albums |
| -------------- | ---------------- | ---------------- | ------ |
| Gold           | 25 plays         | 50 plays         | 10     |
| Platinum       | 50 plays         | 100 plays        | 50     |
| Multi-Platinum | 100 plays        | 200 plays        | 100    |
| Diamond        | 500 plays        | 1000 plays       | 150    |

- Counts are all-time listens and ignore the Charts date range.
- Album plays are whole-album equivalents: each track listen counts as 1/(track count) of an album play.
- Multi-Platinum is shown as "N× Platinum" in the tooltip (plays divided by the Platinum threshold).
- In **Settings → Certifications** you can turn the system off or enable the stricter "Accurate" song thresholds. Album thresholds are the same in both modes.

### Developer Mode

A hidden testing aid, off by default. Open **Settings**, scroll to the CallaTune logo at the bottom and press it five times in a row (pauses of more than 2 seconds reset the count). A dialog confirms it is enabled; repeat the five presses to disable it. While on, "Developer Mode is on" appears under the logo.

- **Inflate plays…** appears in a song's right-click menu. Enter 1 – 100,000 and that many full listens are added to the listening history, which makes it quick to try out certifications and Charts.
- Inflated plays are real history rows (shown in Charts and counted toward certifications). They are not flagged as fake and can't be undone in the app.

All library data stays on your machine in a local SQLite database. The only network requests are the optional lyrics and artist-image lookups, and the update check against GitHub (turn it off in **Settings → Updates**).

## Download

Installers for Windows, macOS and Linux are on the [Releases](../../releases) page.

## Build from source

Requirements: [Node.js](https://nodejs.org) 20+, [Rust](https://rustup.rs) stable, and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS. [CMake](https://cmake.org) is also needed (it builds the Opus decoder). On Linux you also need `libasound2-dev` and `libdbus-1-dev`; `libgtk-layer-shell` is optional and lets the mini player stay on top under native Wayland.

```sh
npm ci
npm run tauri dev     # run in development
npm run tauri build   # produce installers in src-tauri/target/release/bundle
```

## Publishing a release

Bump the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, then push a tag:

```sh
git tag v0.1.1 && git push origin v0.1.1
```

The `Release` workflow builds all platforms and attaches installers to a draft GitHub release. Publish the draft to offer it to users: the in-app updater only sees the latest published release, and only if its version is higher than the installed one. The popup's notes are the `releaseBody` in `.github/workflows/release.yml`, so edit that before tagging to describe what changed.

The workflow needs the update signing key in the repository secret `TAURI_SIGNING_PRIVATE_KEY`, matching the public key in `src-tauri/tauri.conf.json`. Keep a backup of it: without it, installed copies can't be updated.

## License

[MIT](LICENSE)
