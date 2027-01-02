<div align="center">

<img src="packaging/musubi.svg" width="104" alt="Musubi logo: a red and a teal cord tied into a knot">

# Musubi

**Watch anime from your Jellyfin server. Your AniList keeps itself up to date.**

[![Latest release](https://img.shields.io/github/v/release/Koxility/musubi-windows?label=release&color=3b82f6)](https://github.com/Koxility/musubi-windows/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
![Platform: Windows 10 and 11](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-green)
![Rust 1.95+](https://img.shields.io/badge/rust-1.95%2B-green)

[Install](#installation) · [Getting started](#getting-started) · [Using Musubi](#using-musubi) · [Configuration](#configuration) · [Documentation](#documentation)

</div>

Musubi (結び, "knot, connection") is a desktop app for Windows that ties two things together: the anime on your [Jellyfin](https://jellyfin.org) server and your lists on [AniList](https://anilist.co). You watch in the built-in player, and every episode you finish is counted on AniList without you doing anything.

On Linux? That version lives in [Koxility/musubi](https://github.com/Koxility/musubi).

## Features

**Watch** — everything around Jellyfin, marked red in the app.

- A home screen with a banner of random titles from your library, what to continue, what was added recently, your favorites and two genres.
- Your library as a grid or a list, with search, filters for genre, year, status and type, and a page per title with seasons and episodes. A heart on that page marks a Jellyfin favorite, and your favorites have their own tab.
- A built-in player inside the window: resume, next and previous episode, autoplay, audio and subtitle lists, styled ASS subtitles, German tags from file names.
- Preview pictures while you seek, if your server has them.
- Media keys and the media controls of Windows work, and the screen stays on while a video plays.
- A button to skip intros, recaps and credits, or skipping them automatically.

**Track** — everything around AniList, marked teal.

- Finished episodes update your AniList automatically. Changes made offline are queued and sent later.
- Airing titles with a countdown to the next episode, and a `+1` button while an episode that has aired is still open.
- After the last episode, Musubi asks for your score and shows the sequel, if there is one.
- A desktop notification when a new episode of a title you watch has aired, and another one when it is on your server.
- Full list editing for anime and manga: status, progress, score, notes, dates, rewatches and custom lists.
- A profile page with your statistics: time watched, scores, genres, formats and release years.

**Offline** — your own Jellyfin titles on this computer.

- Download a movie, a season or single episodes from the title page. An interrupted download continues where it stopped, every finished file is checked against its size and keeps a checksum for later checks, and downloads stay within a size limit and leave 2 GB free on the drive.

**Connect** — the knot between the two.

- Every Jellyfin season is matched to its own AniList entry. Matches Musubi is unsure about wait for your confirmation and never write to AniList on their own.
- A sync page that compares both sides and fixes differences in either direction.
- A title that is matched but not on your lists yet can be added from its page with one click.

## Requirements

- Windows 10 (version 1809 or newer) or Windows 11, 64-bit x86
- A Jellyfin server you can log in to
- An AniList account

## Installation

### Setup

1. Download [**musubi-x86_64.msi**](https://github.com/Koxility/musubi-windows/releases/latest/download/musubi-x86_64.msi).
2. Run it. It installs Musubi for your user, needs no administrator, and brings everything for playback along.

If Windows shows *Windows protected your PC*, click *More info*, then *Run anyway*. To make sure the file is the one from this page, compare its checksum with the [published one](https://github.com/Koxility/musubi-windows/releases/latest/download/musubi-x86_64.msi.sha256):

```powershell
Get-FileHash musubi-x86_64.msi
```

To remove Musubi, uninstall it under *Settings → Apps* in Windows. Your settings, data and downloads stay; [Configuration](#configuration) lists where they are.

### From source

You need Rust, Visual Studio with the C++ tools and GStreamer; [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md#building-from-source) has the steps.

## Getting started

Start Musubi from the start menu. A short setup walks you through four steps. You can skip any of them and run the wizard again under *Settings → Overview*.

1. **Jellyfin.** Enter your server address, user name and password. The password is only used for this login and is never stored. Or click *Use Quick Connect* and approve the code in a Jellyfin app you are already logged in to. An API key works too.
2. **AniList.** Click *Log in with AniList*. Your browser opens AniList; approve Musubi there and you are logged in. AniList issues a token that is personal to your account, and there is nothing to copy or paste.
3. **Kura.** Optional: the address and an API key of your own [Kura](#kura) server.
4. **Finish.** See what is connected and choose whether finished episodes update AniList automatically.

Musubi then matches your library to AniList in the background. Matches it is unsure about show up on the *Mapping* page for you to confirm or change.

<details>
<summary>Using your own AniList API client, or logging in without a browser</summary>

Musubi logs in through its own AniList API client. Under *Use my own API client or a token* you can enter the client ID of yours instead:

1. Open <https://anilist.co/settings/developer> and create a new client.
2. Use `http://127.0.0.1:47823/callback` as the redirect URL.
3. Paste the client ID into Musubi and log in with your browser.

On a machine without a browser, run `musubi-cli login anilist --pin`. It prints a link to open on another device and takes the token, or the address of the page you land on, in return.

</details>

AniList tokens are valid for one year. Musubi reminds you 14 days before yours expires.

## Using Musubi

| Page | What it is for |
|---|---|
| **Home** | A banner with random titles, then rows for what to continue, what is new, your favorites and two genres |
| **Library** | Browse, search and filter your Jellyfin library and your favorites; open a title for its seasons, episodes and AniList entry |
| **AniList** | Overview with airing titles, the latest changes and everything in progress; your anime and manga lists with editing and `+1` |
| **Profile** | Your AniList statistics for anime and manga |
| **Discover** | Search the sites of your Kura server, see the latest episodes, and request a title |
| **Calendar** | When new episodes come out this week, from Kura |
| **Requests** | Your requests to Kura and its download queue |
| **Search** | Find titles in your library and on Kura, by name or genre, or let it suggest something |
| **Mapping** | Check and change which AniList entry each season belongs to |
| **Sync** | Compare Jellyfin and AniList and apply differences in either direction |
| **Settings** | Overview of connections, storage and updates; playback, the banner, downloads and accounts. Every change is saved at once |

The bar at the top has *Home*, *Library*, *Search*, *AniList* and, with a server connected, *Kura*. AniList and Settings list their pages in a panel on the left, which shrinks to icons in a narrow window. Kura and the library have tabs at the top of the page; in the library these are your libraries and *Downloaded*, which shows what is on this computer. Coming from another page, an area opens at its first tab. *Filters* narrows the list, for example to your favorites. Your name at the right end of the bar opens a menu with *Settings*, the keyboard shortcuts, which accounts are connected, and the version.

The banner on Home takes turns between ten random titles. *Watch Now* plays the next episode you have not seen, and *Trailer* shows up for titles that have one: a file on your server plays in Musubi, a link opens in the browser. Trailers never count as watched. Under *Settings → Home* you choose the library for the banner, and turn off trailers in it. *Reduce motion* under *General* turns off the animations.

Library (under *Filters*) and AniList have a view switch: grid or list, each in three sizes. `Ctrl` + mouse wheel goes through the sizes. Musubi remembers the choice per page. The rows on Home scroll sideways by dragging the cards with the mouse, with a touchpad swipe, `Shift` + mouse wheel or the arrows in the row header.

### Kura

With your own [Kura](https://github.com/Koxility/kura) server you can ask for new titles from within Musubi. Create an API key in Kura under *Settings → User → API keys*, then enter Kura's address and the key under *Settings → Kura* in Musubi. The bar at the top then has a *Kura* area with *Discover*, *Calendar* and *Requests*.

With a user's key, a title you pick becomes a request that an admin of the server decides on. With an admin's key it goes straight into the download queue, and you can accept or reject the requests of others.

### Updates

Musubi checks GitHub for a newer release every time it starts. When one is out, a small blue **Update** pill appears next to your picture at the top right, and the **Update** button under *Settings → Overview* turns blue; otherwise that button is greyed out. The button downloads the setup, verifies its checksum and restarts Musubi to install it. A copy you built yourself gets a link to the release page instead.

While a video plays or a form is open, the restart waits until you are done.

The check is a single request to `api.github.com`. It carries Musubi's version and nothing about your accounts or library.

### Downloads

The download button on a title page fetches the movie or the season on screen; each episode row has its own. Files go to `Musubi` in your videos folder, one folder per title and season. *Settings → Downloads* picks another folder. Downloads you already have stay where they are.

A downloaded episode or movie plays from disk, from its title page or with the play button under *Settings → Downloads*, with or without the server. Where you stopped and what you finished reach Jellyfin once the server answers again, and AniList is counted as always.

Your Jellyfin user needs the permission *Allow media downloading*, which an administrator sets under *Users*. Without it, Musubi says so instead of downloading.

### Skipping intros and credits

While an intro, a recap or the credits play, a button at the bottom right skips them. When the episode ends with the credits, it leads to the next episode instead and counts the current one as watched. Under *Settings → Playback*, each of the three can be off, a button, or skipped automatically. An automatic skip happens once per episode, so you can go back into an intro.

The times come from your Jellyfin server: version 10.10 or newer, with a plugin that detects them, such as [Intro Skipper](https://github.com/intro-skipper/intro-skipper).

When the server has no times for what you play, Musubi asks [TheIntroDB](https://theintrodb.org), a free community database. It sends the ID of the series or movie on TheTVDB, TMDB or IMDb, the season and episode number and the runtime, nothing about you, your accounts or your server; like any website, TheIntroDB sees your IP address. The answers are kept in memory only, until you close Musubi. *Look up missing times online* under *Settings → Playback* switches this off. If neither source has times, no button appears.

### Preview pictures

Point at the seek bar or drag it to see the scene at that place. The pictures come from Jellyfin 10.9 or newer: switch on *Trickplay image extraction* in the settings of the library on your server. Without them the seek bar works as usual.

### Running in the background

Closing the window leaves Musubi in the tray, where it goes on with downloads and tells you about new episodes. Click the icon for the window, or right-click it to quit. Starting Musubi a second time brings back the window as well. Windows 11 may hide the icon behind the arrow in the taskbar; drag it out to keep it in sight.

Both *Keep running when I close the window* and *Start with the computer, in the tray* are under *Settings*.

Under *Settings → General* you can switch this off, or let Musubi start with your computer.

### Keyboard shortcuts

| Keys | Action |
|---|---|
| `Ctrl+1` … `Ctrl+9` | Switch page: Home, Library, AniList, Mapping, Sync, Settings, Profile, Search, Discover (with Kura) |
| `Ctrl+F` | Search |
| `Ctrl` + mouse wheel | Library, AniList: size of the covers |
| `Ctrl+R` | Refresh |
| `Esc` | Close a dialog, a track list, the detail page or the player |
| `Space` / `Ctrl+P` | Play / pause |
| `←` / `→` | Seek 10 s (in the player) |
| `F` / `M` | Fullscreen / mute (in the player) |
| `S` | Skip the intro, recap or credits (in the player) |
| `Ctrl+.` / `Ctrl+,` | Next / previous episode |
| `Ctrl+J` / `Ctrl+K` | Cycle subtitles / audio track |
| `F1` | Show all shortcuts |

The media keys of your keyboard or headphones work too, and the media controls of Windows show what plays with its cover.

### Command line

`musubi-cli.exe` sits in `%LOCALAPPDATA%\Programs\Musubi\bin`.

| Command | Purpose |
|---|---|
| `musubi-cli sync --dry-run` | Show what a sync would change |
| `musubi-cli sync` | Sync without opening the window |
| `musubi-cli login jellyfin` | Log in to Jellyfin; `--api-key` uses an API key instead of the password |
| `musubi-cli login anilist` | Log in to AniList; `--pin` takes a pasted token instead of the browser redirect |
| `musubi-cli logout jellyfin` / `musubi-cli logout anilist` | Log out |
| `musubi-cli quit` | Close a running Musubi |

`musubi.exe gui --hidden` starts the app in the tray, without a window.

## Configuration

Everything can be changed in the app. The settings are stored in `%APPDATA%\musubi\config\config.toml`:

```toml
[jellyfin]
url = "https://jellyfin.example.org"
library_ids = []            # empty = all libraries
# max_bitrate = 8000000     # unset = the server decides

[anilist]
# client_id = "12345"       # only for your own AniList API client
login_flow = "loopback"     # or "pin", for `musubi-cli login anilist`
loopback_port = 47823       # only used with your own client

[kura]
# url = "https://kura.example.org"

[sync]
auto_sync = true
watched_threshold = 0.85    # an episode counts as watched at 85 %
ask_for_score = true        # after the last episode of a title without a score

[player]
autoplay_next = true
skip_intro = "button"       # "off", "button" or "auto"
skip_recap = "button"
skip_credits = "button"
skip_times_online = true    # ask TheIntroDB when Jellyfin has no times
hardware_decoding = true    # decode on the graphics card, where it can

[notifications]
new_episodes = true         # tell me when an episode I am waiting for has aired
on_server = true            # and when it is on my Jellyfin server

[secrets]
backend = "file"            # or "credential-manager" for the one of Windows

[ui]
keep_running = true         # closing the window leaves Musubi in the tray

[ui.library]
mode = "grid"               # or "list"
size = "medium"             # "small", "medium" or "large"

[ui.anilist]
mode = "list"
size = "medium"
```

<details>
<summary>Where Musubi keeps its files</summary>

| Path | Contents |
|---|---|
| `%APPDATA%\musubi\config\config.toml` | Settings |
| `%APPDATA%\musubi\config\credentials.toml` | Login tokens and the Kura API key, in your profile, which other users cannot read |
| `%APPDATA%\musubi\data\musubi.db` | Matches, pending AniList writes, cache |
| `%LOCALAPPDATA%\musubi\cache\images\` | Posters and backdrops |
| `%LOCALAPPDATA%\musubi\logs\` | Logs |

</details>

## Troubleshooting

- **Video playback is not available.** Files of Musubi are missing. Run the setup again; everything except playback works without them.
- **The picture flickers, stutters or stays black.** Turn off *Decode videos on the graphics card* under *Settings → Playback*, and update the driver of your graphics card.
- **No notifications.** Check that Musubi is allowed under *Settings → System → Notifications* in Windows and that *Do not disturb* is off.
- **No media controls.** The N editions of Windows need the *Media Feature Pack*, an optional feature in the Windows settings.
- **AniList changes do not arrive.** They are queued while AniList is unreachable or rate-limited and sent later. The *Sync* page lists what is waiting.
- **Something else.** Quit Musubi, set the environment variable `MUSUBI_LOG` to `debug`, start it again and look at the logs in `%LOCALAPPDATA%\musubi\logs\`, then [open an issue](https://github.com/Koxility/musubi-windows/issues).

Sync from AniList to Jellyfin is manual, specials (season 0) are matched by hand, and the interface is English only. The full list of known limitations is in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md#known-limitations).

## Documentation

- [Changelog](CHANGELOG.md): what changed in each release
- [Architecture](docs/ARCHITECTURE.md): how Musubi works inside, the matching and sync rules, design decisions and known limitations
- [Development](docs/DEVELOPMENT.md): building from source, the checks, the demo backend and the release process

## Contributing

Bug reports and ideas are welcome in the [issue tracker](https://github.com/Koxility/musubi-windows/issues). For code changes, [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) explains how to build Musubi and how to run it against the demo backend, which needs neither a Jellyfin server nor an AniList account. These three have to pass before a pull request:

```bash
cargo fmt --all --check
```

```bash
cargo clippy --workspace --all-targets -- -D warnings
```

```bash
cargo test --workspace
```

## Legal disclaimer

Musubi is a client-side tool. It plays media from a Jellyfin server that you configure and have access to, and it updates the AniList account that you log in to. It does not host, provide, index or distribute any media, and it does not connect to any content source other than the services you set up yourself.

You are responsible for how you use it, for the content on the server you connect to, and for following the laws and terms of service that apply where you live. The project is provided "as is", without warranty of any kind. Its maintainers are not responsible for third-party content, external links, or the availability, accuracy, legality or reliability of outside services.

Musubi is an independent project. It is not affiliated with, endorsed by or sponsored by Jellyfin or AniList; their names and trademarks belong to their respective owners. Questions about content hosted by another service should be directed to that service.

## License

Musubi is free software, licensed under the [MIT License](LICENSE).
