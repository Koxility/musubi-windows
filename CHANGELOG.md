# Changelog

All notable changes to Musubi for Windows are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.11.3] - 2027-01-02

### Fixed

- **Two-line subtitles sit close together again.** Files with Windows line breaks left an empty line between the two.

## [0.11.2] - 2027-01-02

### Added

- **Subtitle settings.** Settings > Playback sets the size of plain text subtitles and whether they sit on a dark box.

### Fixed

- **Italics show** in plain text subtitles.
- **No missing line after a jump.** A line that began before the point you resume or skip to now shows, for streams whose subtitles the server can hand out as a file.

### Changed

- **A new look for subtitles.** Plain text subtitles may use the whole width of the picture, keep the line breaks of the file, and carry a small shadow instead of a dark box.

## [0.11.1] - 2027-01-02

### Fixed

- **Subtitles show every line.** With plain text subtitles (SubRip, WebVTT), a long line such as the translation of a sign hid the dialogue spoken while it was up. All lines now show at once.
- **Position commands are followed.** A line marked `{\an8}` shows at the top instead of printing the command.

## [0.11.0] - 2027-01-02

### Added

- **German tags.** A title page shows *German* or *German Sub* when the file names of its movie or episodes say so (`German`, `German Dub`, `German Sub`, in any case and with spaces, dots, hyphens or underscores). Episodes carry their own tag when they differ.

### Changed

- **Pick audio and subtitles from a list.** The two buttons in the player open a list of tracks, subtitles with *None*. `Ctrl+J` and `Ctrl+K` still switch to the next one, and `Esc` closes an open list before it leaves the player.

## [0.10.5] - 2026-12-28

### Added

- Musubi runs on Windows 10 and 11, with everything the Linux version 0.10.5 can do.
- A setup that needs no administrator and brings everything for playback along.
- Updates install with one click.
- Videos are decoded on the graphics card, where it can.

[Unreleased]: https://github.com/Koxility/musubi-windows/compare/v0.10.5...HEAD
[0.11.3]: https://github.com/Koxility/Musubi-Windows/releases/tag/v0.11.3
[0.11.2]: https://github.com/Koxility/Musubi-Windows/releases/tag/v0.11.2
[0.11.1]: https://github.com/Koxility/Musubi-Windows/releases/tag/v0.11.1
[0.11.0]: https://github.com/Koxility/Musubi-Windows/releases/tag/v0.11.0
[0.10.5]: https://github.com/Koxility/musubi-windows/releases/tag/v0.10.5
