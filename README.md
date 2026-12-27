<p align="center"><img src="brand/logo.svg" alt="Savemancer" width="360" /></p>

# Savemancer for Windows and Linux

[English](README.md) · [Русский](README.ru.md)

A desktop app for [Savemancer](https://savemancer.com/en/), the game save editor. It finds the saves of supported games on your computer, opens them in the same editor as the site and writes them back to the game folder, keeping a backup.

Game support comes from the open [Savemancer modules](https://github.com/savemancer/modules). The app downloads them from cdn.savemancer.com and works offline after the first launch.

## What it does

- **Finds saves by itself.** It uses the save locations from each module and looks in every Steam library, including Proton prefixes on Linux.
- **Writes back to the game folder.** No downloading and replacing files by hand.
- **Backs up before every write.** The last 20 copies of each save are kept. Any copy can be restored in one click, and the restore itself is backed up too.
- **Edits nothing it doesn't understand.** It runs the same modules as the site, with the same rule: patch the original bytes, never rebuild the file.

## Download

Installers are attached to [Releases](https://github.com/savemancer/savemancer-desktop/releases):

| System | File |
|---|---|
| Windows 10/11 | `Savemancer_x.y.z_x64-setup.exe` or `.msi` |
| Linux | `.AppImage` (any distro), `.deb` (Debian, Ubuntu), `.rpm` (Fedora) |

The app is not code-signed yet, so Windows SmartScreen may warn on the first launch. Choose **More info → Run anyway**.

## Security

- **Module code runs in a Web Worker with no network access.** The worker is created from a blob, so it inherits the window's CSP (`connect-src` allows only Tauri IPC).
- **Every module bundle is checked against the catalog before it runs.** Its sha384 must match the catalog's `integrity`, as on the site. A tampered cached copy is never used.
- **The UI can only touch your saves.** It reads and writes only files the app found by scanning or that you picked in a native dialog. Writes go through a temporary file and a rename, so a crash never leaves a half-written save.
- **Nothing is sent anywhere.** The only network requests are the catalog and module downloads.

## Build from source

Requirements:
- Node.js 22+;
- Rust stable;
- on Linux, the [Tauri system libraries](https://v2.tauri.app/start/prerequisites/). On Debian and Ubuntu:

  ```sh
  sudo apt install libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf
  ```

Then:

```sh
npm ci
npm run tauri dev      # run with hot reload
npm run tauri build    # installers in target/release/bundle/
```

Run the tests:

```sh
cargo test -p savemancer-core                                     # save search, backups, integrity, offline cache
cargo run -p savemancer-core --example scan -- registry.json      # what the app would find on this machine
cargo run -p savemancer-core --example cdn                        # download and check every live module
```

### Layout

| Path | What |
|---|---|
| `crates/core` | Platform logic, with no UI and no Tauri, covered by `cargo test`: save locations, Steam libraries, backups, the CDN client and its cache |
| `src-tauri` | A thin Tauri shell: commands over the core, plus native dialogs |
| `ui` | The web UI: catalog, found saves, the schema editor and the module worker |
| `ui/src/sdk` | Types copied from the modules SDK (`npm run sync-sdk`) |

### How saves are found

Modules describe locations as text for people (`module.json → saveLocations`). The app turns each one into a glob:

| In the module | On disk |
|---|---|
| `C:\Program Files (x86)\Steam\…`, `~/.local/share/Steam/…` | every Steam root. Paths under `steamapps/` are looked up in every library |
| `<Steam game folder>` | `<library>/steamapps/common/*` |
| `%APPDATA%`, `%LOCALAPPDATA%`, `%USERPROFILE%`, `~` | the user's folders |
| any other `<…>` (`<Steam ID>`, `<World>`) | `*` |

Locations for another OS (and macOS ones) are skipped. Files must match the module's `files` patterns.

## Releases

Push a tag such as `v0.1.0`. GitHub Actions builds the Windows and Linux installers and attaches them to a draft release.

## License

[MIT](LICENSE)
