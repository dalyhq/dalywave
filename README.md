<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/banner-dark.webp">
  <img alt="DalyWave: a music server you run yourself, with apps for every screen you own" src="docs/images/banner-light.webp">
</picture>

<p align="center">
  English · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a>
</p>

DalyWave is a music server you run yourself, in the spirit of Jellyfin or Plex, but made only for
music. Point it at a folder of audio files: it reads the tags and covers, analyses the sound on your
own hardware and turns the collection into a library with an endless personal radio, smart mixes and
DJ-style transitions between tracks. There is a web interface and native apps.

People sign in with accounts on the server itself or through any OpenID Connect provider. Nothing is
sent to outside recommendation or AI services: the analysis models run in a container next to the
server.

DalyWave is young (version 0.2). Expect rough edges and changes between releases.

<p align="center">
  <img src="docs/images/home.jpg" alt="Home screen with My Wave and the player on iPad" width="100%">
</p>

<p align="center">
  <img src="docs/images/phone-player.jpg" alt="Player on iPhone" width="32%">
  <img src="docs/images/phone-how-picked.jpg" alt="Map of how the wave picked the current track" width="32%">
  <img src="docs/images/phone-light.jpg" alt="Player in the light theme" width="32%">
</p>

<p align="center">
  <img src="docs/images/taste.jpg" alt="My taste page" width="49%">
  <img src="docs/images/library-light.jpg" alt="Library in the light theme" width="49%">
</p>

<p align="center"><sub>The screenshots show the demo library: Creative Commons music listed in
<a href="docs/demo/LICENSES.md">docs/demo/LICENSES.md</a>.</sub></p>

## Features

**Your music folder**

- Plays FLAC, MP3, AAC, Vorbis, WAV, ALAC, AIFF, Opus, APE, WavPack and Musepack files from your
  folders. Files are only read, never moved or modified.
- Reads the tags as they are (artists, album artist, track and disc numbers, genre, ISRC, MusicBrainz
  IDs, ReplayGain), with the folder path as a fallback. Embedded covers or `cover.jpg` and similar files.
- Watches the folders for changes. Renamed and moved files are recognised, so likes, playlists and
  history stay attached.
- Formats that browsers cannot play get a lossless or AAC copy on first play. Smaller Opus copies for
  slow mobile connections.
- Liked songs, playlists with folders, albums, artists and listening history. Loudness normalisation,
  a waveform seek bar and a 10-band equaliser.
- Synced lyrics from [LRCLIB](https://lrclib.net), with a full-screen view and tap to seek.
- Track credits from MusicBrainz and an artist summary from Wikipedia, for files with ISRC tags.

**Recommendations computed on your server**

- **My Wave**: endless personal radio that learns from likes and skips, with settings for activity,
  mood, familiar versus new, and language. The wave can also start from a track, an artist, an album,
  a playlist or a few words.
- Audio analysis on the CPU: tempo, key, energy, mood, voice and a beat grid for every track.
- Search by sound: describe it in words ("calm instrumental for work") and get matching tracks.
  Playlists from a short description.
- **My taste**: the facets of your taste, the month in numbers, "less like this". Every wave pick
  explains why it was chosen and can be shown on a map next to your taste.
- Daily mixes, a weekly discovery playlist, forgotten favourites and what you have on repeat.

**Playback**

- Gapless playback and crossfades. In the native apps, beat-matched DJ transitions: the next track
  is aligned to the phrase, tempo-matched and brought in with a bass swap, filter or echo.
- "Arrange as a set" orders a playlist by key, tempo and energy.
- Every browser tab and app is a device: play on one, control from another. The apps can move
  playback between Mac and iPhone when your headphones switch.
- Offline in the apps: keep tracks, albums and playlists on the device, plus a rotating reserve of
  wave tracks.

**Together**

- Friends, what they are listening to, taste match, private session.
- Collaborative playlists.
- Jam sessions that guests join by a link, without an account. Party mode: a full-screen view for a
  TV with a QR code for guests.
- Year in review from your listening history.
- Link previews for messengers, an embeddable player, a vertical video of a track with its cover,
  waveform and a line of lyrics, and a "now playing" overlay for streaming software.

**Import and export**

- Import from a Spotify data export, a Yandex Music playlist link, lists of "Artist — Title", CSV
  (Exportify) and M3U. Tracks are matched with the music on your server.
- Export the library, liked songs or a playlist as CSV, M3U8, JSON or a ZIP archive.

**Server**

- Accounts on the server and any number of OpenID Connect providers (Authentik, Keycloak, Pocket ID,
  Google and others). A first-run screen creates the administrator. Invites with a role and an
  expiry date, roles `admin` and `listener`.
- File storage in a local folder or in S3-compatible storage (Cloudflare R2, MinIO, SeaweedFS).
- Admin panel: library scan and skipped files, health of every component, people and sessions, who
  is listening now, audit log, storage use, per-listener recommendation details.
- Notifications in the app and through Web Push. Push to iPhone and iPad goes through APNs and needs
  the Apple key of the team that signed the app, so it works with your own build of the iOS app, not
  with the App Store version.
- The server announces itself on the local network (mDNS), so the apps can find it without typing an
  address. In Docker this needs host networking.
- OpenAPI 3.1 description at `/api/openapi.json`.
- Interface in English, Russian and Ukrainian, dark and light themes.

### Optional modules

Both are off by default and are turned on separately with environment variables. Without them
DalyWave works with the music on your server only.

**Deezer catalog** (`DALYWAVE_DEEZER=true`). Uses the public Deezer API for metadata: search across
the whole catalog, full artist and album pages, similar artists, charts, upcoming releases, the
"Discover" feed, search for guests in Jam sessions and a scout that finds new music for the wave from
30-second previews. Files from your folder are matched with Deezer for higher-resolution covers.
Deezer provides metadata and previews, not full tracks: catalog tracks that are not on your server do
not play in full.

**Downloader** (`DALYWAVE_DOWNLOADER=true`). Fetches recordings with
[yt-dlp](https://github.com/yt-dlp/yt-dlp), either through the `fetcher` service on the server or on a
desktop computer running the app. It works together with the Deezer catalog and also enables short
music video clips in the player and downloads of new releases from followed artists. Downloading from
YouTube may violate its terms of service and the copyright law of your country. Whoever enables this
module is responsible for using it lawfully. Details are in
[docs/self-hosting/music.md](docs/self-hosting/music.md).

## Quick start

You need a machine with Docker. For the apps the server must be reachable over HTTPS: they accept
plain HTTP only for `localhost`.

```sh
mkdir dalywave && cd dalywave
curl -fsSLO https://raw.githubusercontent.com/dalyhq/dalywave/main/infra/selfhost/docker-compose.yml
curl -fsSL -o .env https://raw.githubusercontent.com/dalyhq/dalywave/main/infra/selfhost/.env.example
# edit .env: the public address, the secret key, a database password and the path to your music folder
docker compose up -d
```

Then open the site and create the administrator right away: until then the first-run screen is open
to anyone who reaches the server.

The images are `ghcr.io/dalyhq/server` (API, job worker and web interface), `ghcr.io/dalyhq/ml`
(audio analysis) and `ghcr.io/dalyhq/fetcher` (the optional downloader). The full guide is
[docs/self-hosting/install.md](docs/self-hosting/install.md), the example settings are in
[infra/selfhost/.env.example](infra/selfhost/.env.example) and the compose file is
[infra/selfhost/docker-compose.yml](infra/selfhost/docker-compose.yml).

On a NAS or for a quick try there is one container with everything inside: see
[DalyWave in one container](docs/self-hosting/all-in-one.md). It has no sound analysis unless you add
the `ml` container next to it.

```sh
docker run -d --name dalywave --restart unless-stopped -p 8400:8400 \
  -e DALYWAVE_PUBLIC_URL=http://192.168.1.20:8400 \
  -v dalywave:/data -v /srv/music:/music:ro ghcr.io/dalyhq/all-in-one:latest
```

With [Dokploy](https://dokploy.com) it takes one import: see
[Dokploy](docs/self-hosting/install.md#dokploy) in the guide.

More on configuration:

- [Sign-in and roles](docs/self-hosting/auth.md): own accounts, OpenID Connect providers, invites
- [Music folders and optional modules](docs/self-hosting/music.md)
- [File storage](docs/self-hosting/storage.md): local folder or S3

Some of these guides are only in Russian and Ukrainian for now.

## Apps

**Web.** The server serves the interface itself; open your server's address in a browser. It can be
added to the home screen of a phone.

**iPhone, iPad and Apple TV.** [DalyWave on the App Store](https://apps.apple.com/app/id6833942272).
The app connects to any DalyWave server: type its address or pick one found on your network. The
Apple TV signs in with a code on the screen or from an iPhone nearby. The Apple Watch app is a remote
for the iPhone app. The iPhone app also has widgets, Siri shortcuts, a share extension, AirPlay and
offline downloads.

**macOS, Windows and Android.** Native apps with the same audio engine: DJ transitions, offline
downloads and system media controls; on the computer also a mini player, Discord status and, on macOS,
a screensaver. Installers are attached to the
[latest release](https://github.com/dalyhq/dalywave/releases/latest) with their SHA-256; the site of
your own server links to them as well. If there is no file for your system yet, build it yourself:
[apps/apple](apps/apple) with Xcode 27 and XcodeGen,
[apps/windows/scripts/pack.ps1](apps/windows/scripts/pack.ps1) with the .NET 10 SDK, and
[apps/android](apps/android) with `./gradlew assembleRelease`. All of them need Rust.

**Stream Deck.** A plugin with playback controls for whichever device is playing:
[apps/streamdeck](apps/streamdeck).

## Repository layout

```
apps/ui            Nuxt interface: the website and the admin panel
apps/apple         native apps for macOS, iPhone and iPad (Swift, SwiftUI)
apps/android       native Android app (Kotlin, Jetpack Compose)
apps/windows       native Windows app and its installer (C#, WinUI 3)
apps/shell         previous Tauri apps; Xcode targets for Apple TV, Watch and widgets
apps/streamdeck    Stream Deck plugin
crates/server      Rust server: API, sign-in, library, recommendations, job worker
crates/protocol    API types shared by the server and the apps
crates/client      native client core: audio engine, offline downloads, local store, sync
crates/taste       taste model
crates/transitions DJ transitions and set ordering
crates/textmatch   fuzzy matching of titles for search
services/ml        audio analysis (Python, ONNX Runtime)
services/fetcher   optional downloader (Python, yt-dlp)
infra              Dockerfile and compose files
docs               conventions, decisions, data model, self-hosting guides
```

## Development

Local setup, commands, tests and conventions are in [CONTRIBUTING.md](CONTRIBUTING.md). Report
security problems privately, as described in [SECURITY.md](SECURITY.md).

## License

The source code of DalyWave is available under the
[PolyForm Noncommercial License 1.0.0](LICENSE). You may run it for yourself, your family and
friends, change it, and share it or your fork for any noncommercial purpose, as long as you pass on
the license and its `Required Notice` line. Commercial use needs a separate agreement with the
author. Versions before 0.2.0 came out under the AGPL-3.0 and are no longer in this repository; copies
received under it stay under it.

Programs that DalyWave runs beside itself keep their own licenses, for example the YouTube token
server [bgutil](https://github.com/Brainicism/bgutil-ytdlp-pot-provider) (GPL-3.0) and FFmpeg.

The `ml` service uses third-party models that keep their own licenses. CLAP, Beat This! and S-KEY
ship in its image, with their license texts in `/usr/share/doc/dalywave-ml`. The MTG models
(Discogs-EffNet and its classifier heads) are licensed CC BY-NC-SA 4.0, for non-commercial use only,
so they are not in the image: the container downloads them from their authors on first start, into
the `ml-models` volume, and writes their attribution next to them. The list of models and licenses is
in [services/ml/README.md](services/ml/README.md).
