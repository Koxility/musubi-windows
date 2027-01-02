# Development

## Building from source

You need:

- Rust 1.95 or newer from [rustup](https://rustup.rs), with the MSVC toolchain
- Visual Studio 2022 or its Build Tools with *Desktop development with C++*
- [GStreamer](https://gstreamer.freedesktop.org/download/) 1.28 for MSVC x86_64, installed with the *development* files

SQLite is compiled in. Tell the build where GStreamer is; the paths depend on where you installed it. In a new terminal:

```powershell
[Environment]::SetEnvironmentVariable('PKG_CONFIG_PATH', 'C:\gstreamer\1.0\msvc_x86_64\lib\pkgconfig', 'User')
```

```powershell
[Environment]::SetEnvironmentVariable('Path', [Environment]::GetEnvironmentVariable('Path', 'User') + ';C:\gstreamer\1.0\msvc_x86_64\bin', 'User')
```

`pkg-config` itself comes with the development files of GStreamer. Open another terminal and start the app:

```powershell
cargo run -p musubi --bin musubi
```

A copy started like this uses the same settings as an installed one, but both can run at the same time.

The account menu and the overview of the settings show the version and git commit of the running build, e.g. `v0.1.0 · 218b921`. `crates/musubi-gui/build.rs` embeds the commit. If the commit doesn't match your checkout, you started an older build.

## Checks

```bash
cargo test --workspace
```

```bash
cargo clippy --workspace --all-targets -- -D warnings
```

```bash
cargo fmt --all --check
```

The end-to-end tests in `crates/musubi-core/tests/e2e.rs` run against mock servers for Jellyfin and AniList and a scripted player. `plays_common_formats…` in `musubi-gui` plays the short clips in `crates/musubi-gui/tests/media` through GStreamer. No test needs the network, unless you ask for the ignored one.

A pull request and a push to `main` run all of this on a Windows machine at GitHub (`.github/workflows/build.yml`). A second job meanwhile builds the setup, installs it and tries the installed app with `packaging/smoke-test.ps1`. The setup and pictures of the app are attached to the run.

## Running without real servers

The demo backend starts mock Jellyfin, AniList and Kura servers and prints their URLs. Jellyfin accepts any user name and password. An optional video file gets streamed for every episode:

```bash
cargo run -p musubi-core --example demo_backend -- path/to/video.mkv
```

Debug builds send AniList requests to `MUSUBI_DEV_ANILIST_ENDPOINT` when it is set; point it at the printed AniList URL. Release builds ignore the variable.

With `--update` the demo also stands in for GitHub and announces a release far ahead of any real one. It prints an `UPDATE` URL; point `MUSUBI_DEV_UPDATE_ENDPOINT` at it (debug builds only) to see the entry in the account menu and the active button in Settings. Without the variable the app asks GitHub and shows itself as up to date.

The demo serves generated artwork, anime and manga lists and profile statistics, so every page has content. With `--login` it also logs the profile in `%APPDATA%\musubi` in to all of them. **This replaces the logins in your own profile.** Rename `%APPDATA%\musubi` first if you use Musubi on this computer:

```bash
cargo run -p musubi-core --example demo_backend -- --login
```

The first show has a trailer file, which plays the video given on the command line; some of the others have a trailer link.

With `--large` the library holds 600 titles instead of 6, to check scrolling and speed.

## Code layout

The workspace is split into crates whose dependencies only point downwards. The GUI talks to the core and nothing else. See [ARCHITECTURE.md](ARCHITECTURE.md) for the crate diagram, the matching and sync rules, and known limitations.

Everything is written in English: code comments, UI, docs and commit messages. Older code still has German comments; translate them when you change that code.

## Releasing

1. Set the version in `Cargo.toml` (`[workspace.package]`) and run `cargo build` once, so `Cargo.lock` picks up the new version. The workflow builds with `--locked` and fails otherwise.
2. Add a `## [x.y.z] - YYYY-MM-DD` section to `CHANGELOG.md`. It becomes the text of the GitHub release, which the app shows after the update.
3. Get it onto `main`, then fetch it, tag and push. Without the fetch, `origin/main` can be stale and the tag lands on an older commit; the release then fails because the version doesn't match.

```bash
git fetch origin main
```

```bash
git tag -a vx.y.z -m "Musubi x.y.z" origin/main
```

```bash
git push origin vx.y.z
```

The tag starts `.github/workflows/release.yml`. It runs the same build and checks as every push and publishes a GitHub release only if all of them pass, with the CHANGELOG section as its notes. The setup is attached twice: as `musubi-x.y.z-x86_64.msi`, which the app downloads for an update, and as `musubi-x86_64.msi` for the version-less `releases/latest/download/` link in the README and on the website.

### The setup

`packaging/package.ps1 x.y.z` packs it after `cargo build --release --locked -p musubi`. It collects the programs, the GStreamer plugins named in the script and every library they load, and builds an MSI from `packaging/musubi.wxs` with WiX 3.14. It refuses to run when the version doesn't match `Cargo.toml` or the CHANGELOG has no section for it.

A format that does not play in the installed app, but does with a full GStreamer, needs another plugin in that list. Check its licence first: nothing under the GPL may go in.

`UpgradeCode` in `musubi.wxs` must stay the same for good. Windows recognises earlier versions by it. With `-WithNext` the script also builds the same files as a newer version, which the smoke test updates to.

### The website

`site/` is a plain page without a build step. A push to `main` that changes it publishes it through `.github/workflows/pages.yml`.

## Taking over changes from Linux

[Koxility/musubi](https://github.com/Koxility/musubi) is the Linux version. Both share their history up to 0.10.5, so its changes can be merged:

```bash
git fetch --no-tags https://github.com/Koxility/musubi.git master && git merge FETCH_HEAD
```

Leave out its tags; they would collide with the ones here. Expect conflicts in `crates/musubi-core/src/desktop/`, `updates.rs`, the docs and the packaging. Keep this side there, and Linux-only code out.
