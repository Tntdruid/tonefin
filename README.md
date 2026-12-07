<p align="center"><img src="assets/icon.png" width="160" alt="Tonefin logo"></p>

<h1 align="center">Tonefin</h1>

<p align="center"><i>A music player for Jellyfin · En musikafspiller til Jellyfin</i></p>

<p align="center"><a href="https://github.com/Tntdruid/tonefin/actions/workflows/ci.yaml"><img src="https://github.com/Tntdruid/tonefin/actions/workflows/ci.yaml/badge.svg" alt="CI"></a></p>

🇬🇧 [English](#english) · 🇩🇰 [Dansk](#dansk)

---

## English

Tonefin is a small music player for Windows that plays music from a Jellyfin server and **always reports playback back to Jellyfin**: "now playing", progress every 10 seconds, pause and stop. It was made because Jellyfin Media Player often stops reporting (after sleep or a network change), so plays and skips go missing in [Jellyfin Music Stats](https://github.com/Tntdruid/jellyfin-music-stats) and in Jellyfin's own dashboard. The app is in English and Danish: it follows the Windows language, and you can switch under Settings. Tonefin is an independent project and not affiliated with the Jellyfin project.

- Log in with server address, username and password. The password is not stored; only the access token Jellyfin hands out, encrypted with Windows (DPAPI).
- Or log in with Quick Connect: the app shows a code, which you approve in Jellyfin in the browser or on your phone under **User menu → Quick Connect**
- Browse albums, artists, songs and playlists, and search. Your playlists are also listed in the sidebar.
- Favourites: mark songs, albums and artists with a heart and find them all on one page
- Play an album, artist or playlist with a queue: next/previous, pause, seeking, shuffle, "play next" and "add to queue"
- Album cover and a "now playing" page with the queue
- Home page with recently added albums and recently and most played songs; albums can be sorted and filtered by genre
- Remembers where you were: close Tonefin mid-song, and next time the queue is back with the song paused at the same spot
- Repeat the queue or the current song
- Equal loudness using Jellyfin's audio normalization, per song or per album
- Updates itself: downloads the new version from GitHub, checks its SHA-256 and restarts
- Instant Mix: an endless radio based on a song, album, artist or playlist
- Create playlists, add and remove songs, rename and delete playlists, or save the queue as a playlist
- Dark title bar that blends in with the app, and previous / play / next buttons on the taskbar thumbnail
- Play on network players (DLNA/UPnP) such as AV receivers and TVs, while Tonefin keeps reporting to Jellyfin
- Media keys and the Windows media overlay work
- Formats the built-in player can't decode are converted to MP3 by Jellyfin automatically

### How reporting stays reliable

Tonefin is a Tauri app (Rust + Microsoft Edge WebView2, about 6 MB). Its page is never throttled, so reporting keeps running when the window is minimised.

- `POST /Sessions/Playing` when a track starts, `/Sessions/Playing/Progress` every 10 seconds and immediately on pause, resume, seek and volume changes, and `/Sessions/Playing/Stopped` when a track ends, is skipped or the app closes
- A report that fails is retried on the next tick. Stop reports that could not be delivered are queued and sent in order before anything else.
- After sleep or the network coming back, the app reports right away. If nothing got through for more than 4 minutes (Jellyfin drops idle sessions after about 5), playback is announced again with a fresh `Playing`.
- If the audio stream breaks, it is restarted from the same position
- The sidebar shows whether reporting works ("Rapporterer til Jellyfin") or not ("Jellyfin svarer ikke – prøver igen"). "Vis log" opens a log file.

### Running

Download `Tonefin-<version>-portable.exe` and start it. It isn't code-signed, so Windows SmartScreen may ask you to confirm the first time (**More info → Run anyway**). It needs Microsoft Edge WebView2, which is part of Windows 11. Settings, the log and the player's cache are stored in a `Tonefin-data` folder next to the exe, so the whole app can be moved or deleted as one folder; the login is kept in Windows Credential Manager. If that folder can't be written to (for example under Program Files), `%APPDATA%\Tonefin` is used instead.

### Development

Requires Node.js 20 or newer, Rust (`rustup`) and Visual Studio Build Tools with C++. The page is `src/renderer`; `src/tauri/bridge.js` connects it to the shared modules (Jellyfin client, reporting, DLNA) and to the Rust side in `src-tauri`.

```bash
npm install
npm start          # run the app (tauri dev)
npm test           # JavaScript unit tests
cd src-tauri && cargo test   # Rust unit tests
npm run dist       # build dist/Tonefin-<version>-portable.exe
```

`node dev/mock-jellyfin.js` starts a fake Jellyfin on port 8097 with one album, for trying the app and watching exactly what it reports. `GET /__down?on=1` makes it drop reports to simulate a network failure, and `GET /__log` lists every report. Set `JMP_DATA_DIR` to keep test settings apart from your real ones, and `TONEFIN_DEBUG_PORT` to open the page to Chrome DevTools.

---

## Dansk

Tonefin er en lille musikafspiller til Windows, der spiller musik fra en Jellyfin-server og **altid rapporterer afspilningen tilbage til Jellyfin**: "spiller nu", fremskridt hvert 10. sekund, pause og stop. Den er lavet, fordi Jellyfin Media Player tit holder op med at rapportere (efter dvale eller netværksskift), så lytninger og skips forsvinder i [Jellyfin Music Stats](https://github.com/Tntdruid/jellyfin-music-stats) og i Jellyfins eget kontrolpanel. Appen findes på dansk og engelsk: den følger Windows' sprog, og du kan skifte under Indstillinger. Tonefin er et uafhængigt projekt og har ikke noget med Jellyfin-projektet at gøre.

- Log ind med serveradresse, brugernavn og kodeord. Kodeordet gemmes ikke, kun den adgangsnøgle Jellyfin giver, krypteret med Windows (DPAPI).
- Eller log ind med Lyn-forbind: appen viser en kode, som du godkender i Jellyfin i browseren eller på telefonen under **Brugermenu → Lyn-forbind**
- Gennemse albums, kunstnere, sange og playlister, og søg. Dine playlister vises også i sidepanelet.
- Favoritter: markér sange, albums og kunstnere med et hjerte og find dem alle på én side
- Afspil et album, en kunstner eller en playliste med kø: næste/forrige, pause, spoling, bland, "afspil som næste" og "tilføj til kø"
- Albumcover og en "Spiller nu"-side med køen
- Forside med senest tilføjede albums og senest og mest afspillede sange; albums kan sorteres og filtreres efter genre
- Husker, hvor du var: luk Tonefin midt i et nummer, og næste gang er køen tilbage med nummeret på pause samme sted
- Gentag køen eller det aktuelle nummer
- Ens lydstyrke med Jellyfins lydstyrkenormalisering, pr. nummer eller pr. album
- Opdaterer sig selv: henter den nye version fra GitHub, tjekker dens SHA-256 og genstarter
- Instant Mix: en uendelig radio ud fra en sang, et album, en kunstner eller en playliste
- Opret playlister, tilføj og fjern sange, omdøb og slet playlister, eller gem køen som playliste
- Mørk titellinje, der flyder sammen med appen, og knapper til forrige / afspil / næste på miniaturebilledet i proceslinjen
- Afspil på netværksafspillere (DLNA/UPnP) som AV-receivere og tv, mens Tonefin bliver ved med at rapportere til Jellyfin
- Medietaster og Windows' medieoverlay virker
- Formater, som den indbyggede afspiller ikke kan afkode, bliver automatisk konverteret til MP3 af Jellyfin

### Sådan forbliver rapporteringen pålidelig

Tonefin er en Tauri-app (Rust + Microsoft Edge WebView2, cirka 6 MB). Dens side bliver aldrig sat ned i fart, så rapporteringen fortsætter, når vinduet er minimeret.

- `POST /Sessions/Playing`, når et nummer starter, `/Sessions/Playing/Progress` hvert 10. sekund og straks ved pause, genoptagelse, spoling og ændret lydstyrke, og `/Sessions/Playing/Stopped`, når et nummer slutter, springes over, eller appen lukkes
- En rapport, der fejler, prøves igen ved næste tik. Stop-rapporter, der ikke kunne leveres, sættes i kø og sendes i rækkefølge før alt andet.
- Efter dvale, eller når netværket kommer tilbage, rapporterer appen med det samme. Er intet nået igennem i mere end 4 minutter (Jellyfin dropper inaktive sessioner efter cirka 5), annonceres afspilningen igen med en ny `Playing`.
- Går lydstrømmen i stykker, startes den igen fra samme sted
- Sidepanelet viser, om rapporteringen virker ("Rapporterer til Jellyfin") eller ej ("Jellyfin svarer ikke – prøver igen"). "Vis log" åbner en logfil.

### Kør den

Hent `Tonefin-<version>-portable.exe` og start den. Den er ikke kodesigneret, så Windows SmartScreen beder dig måske bekræfte første gang (**Flere oplysninger → Kør alligevel**). Den kræver Microsoft Edge WebView2, som er en del af Windows 11. Indstillinger, log og afspillerens cache gemmes i mappen `Tonefin-data` ved siden af exe'en, så hele appen kan flyttes eller slettes som én mappe; login gemmes i Windows' Credential Manager. Kan der ikke skrives i den mappe (fx under Program Files), bruges `%APPDATA%\Tonefin` i stedet.

### Udvikling

Kræver Node.js 20 eller nyere, Rust (`rustup`) og Visual Studio Build Tools med C++. Siden ligger i `src/renderer`; `src/tauri/bridge.js` forbinder den med de fælles moduler (Jellyfin-klient, rapportering, DLNA) og med Rust-delen i `src-tauri`.

```bash
npm install
npm start          # kør appen (tauri dev)
npm test           # JavaScript-unit-tests
cd src-tauri && cargo test   # Rust-unit-tests
npm run dist       # byg dist/Tonefin-<version>-portable.exe
```

`node dev/mock-jellyfin.js` starter en falsk Jellyfin på port 8097 med ét album, så du kan prøve appen og se præcis, hvad den rapporterer. `GET /__down?on=1` får den til at droppe rapporter for at simulere netværksfejl, og `GET /__log` viser alle rapporter. Sæt `JMP_DATA_DIR` for at holde test-indstillinger adskilt fra dine rigtige, og `TONEFIN_DEBUG_PORT` for at åbne siden for Chrome DevTools.

---

<!-- jellyfin-projects:start -->
## More Jellyfin projects / Flere Jellyfin-projekter

| | 🇬🇧 | 🇩🇰 |
|---|---|---|
| [Jellyfin Music Stats](https://github.com/Tntdruid/jellyfin-music-stats) | Home Assistant add-on with music listening stats: top lists, genres, moods, Wrapped | Home Assistant-add-on med lyttestatistik for musik: top-lister, genrer, humør, Wrapped |
| [Jellyfin Video Stats](https://github.com/Tntdruid/jellyfin-video-stats) | Home Assistant add-on with viewing stats for movies, series and YouTube videos: progress, binges, transcoding, Wrapped | Home Assistant-add-on med seerstatistik for film, serier og YouTube-videoer: fremdrift, binge, transcoding, Wrapped |
| [Auto Artist Playlists](https://github.com/Tntdruid/jellyfin-plugin-auto-artist-playlists) | Jellyfin plugin that hearts the songs you listen to and adds them to a playlist per artist | Jellyfin-plugin, der giver hjerte til de sange, du hører, og samler dem i en playliste pr. kunstner |
| [Episode Title Fixer](https://github.com/Tntdruid/jellyfin-plugin-episode-title-fixer) | Jellyfin plugin that replaces placeholder episode titles like "Episode 11" with the original title | Jellyfin-plugin, der erstatter pladsholdere som "Afsnit 11" med afsnittets originale titel |
| [TvFin](https://github.com/Tntdruid/TvFin) | Minimal Jellyfin player for Samsung Tizen TVs: Quick Connect, resume where you left off, chapters, subtitles, auto-play next episode | Minimal Jellyfin-afspiller til Samsung Tizen-TV: Quick Connect, fortsæt hvor du slap, kapitler, undertekster, automatisk næste afsnit |
<!-- jellyfin-projects:end -->
