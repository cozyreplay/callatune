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

All library data stays on your machine in a local SQLite database. The only network requests are the optional lyrics and artist-image lookups.

## Download

Installers for Windows, macOS and Linux are on the [Releases](../../releases) page.

## Build from source

Requirements: [Node.js](https://nodejs.org) 20+, [Rust](https://rustup.rs) stable, and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS. On Linux you also need `libasound2-dev`.

```sh
npm ci
npm run tauri dev     # run in development
npm run tauri build   # produce installers in src-tauri/target/release/bundle
```

## Publishing a release

Bump the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, then push a tag:

```sh
git tag v0.1.0 && git push origin v0.1.0
```

The `Release` workflow builds all platforms and attaches installers to a draft GitHub release.

## License

[MIT](LICENSE)
