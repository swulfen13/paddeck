# PadDeck – turn your iPad into a Stream Deck for your PC

PadDeck is a free, open-source Stream Deck alternative. A small **companion program on your Windows PC** controls the PC and serves a touch dashboard as a **web app** – open it in Safari on your iPad (or any tablet/phone browser) and you're done. **No app store, no extra installs.**

Build your own dashboard out of widgets – drag them around, resize them, put them on as many tabs as you like.

> 🇩🇪 **Deutsch?** Kurzanleitung ganz unten: [Auf Deutsch](#auf-deutsch).
> The app UI is currently in German.

## What it can do

| Area | Widgets |
|---|---|
| **Audio** | Mixer with a fader per app + live meters, single sliders / faders for one app, mute buttons, volume +/–, switch output device (headphones ↔ speakers), switch microphone, mute Windows mic |
| **Music** | Now playing with album cover (Spotify, browsers, any app Windows shows in its media popup), play/pause/skip, like the current song in Spotify, **karaoke lyrics** that light up word by word, **your Spotify playlists** (optional, see below) |
| **Apps** | Focus bar of open windows, start any program or game from the Start menu (search + favourites), single "launch this app" buttons |
| **Keys** | Buttons for any key combo (`ctrl+shift+m`, `win+shift+s`, `f13` …) or actions, e.g. Discord mute/deafen, screenshot, virtual desktops |
| **System** | CPU history, RAM, task manager with "end process", virtual desktops, lock / screen off / sleep / restart / shut down |
| **Soundboard** | Plays sounds from [Potato Clips](#optional-soundboard-via-potato-clips) (optional) |
| **Voice** | Say commands in English – *"next song"*, *"spotify to 40"*, *"mute discord"*, *"open steam"* – recognized **locally** on your PC ([details](#voice-commands)) |
| **Extras** | Clock, timer |

Everything is a widget: tap **Bearbeiten** (edit), then move, resize, add, delete and configure widgets, and create, rename and reorder tabs. The layout is saved on the iPad.

## Requirements

- A **Windows 10 or 11** PC
- An **iPad** (or any tablet / phone with a modern browser – the layout is made for an iPad in landscape)
- Both in the **same Wi-Fi / network**

## Quick start (2 minutes)

1. Download **`PadDeck-Companion.exe`** from the [latest release](https://github.com/swulfen13/paddeck/releases/latest) and **double-click** it.
   If Windows asks about the firewall, allow access for **private networks**.
   (Windows SmartScreen may warn because the EXE isn't signed: *More info → Run anyway*.)
2. The window shows a **link** and a **QR code**. On the iPad, **scan the QR code with the camera** (or type the link into Safari).
3. PadDeck opens and connects automatically. Done!

**Tip:** In Safari tap **Share → Add to Home Screen**. PadDeck then starts like an app, in full screen, already connected.

**Keep the screen on:** browsers only allow that over HTTPS, so set the iPad to *Settings → Display & Brightness → Auto-Lock → Never* while you use PadDeck.

The link contains your 6-digit pairing code (`http://<PC-IP>:39871/?code=123456`). Without the code you can still open the page, then type the code shown in the companion window.

## Optional: Spotify playlists

Playing a playlist from the iPad uses Spotify's official Web API. You need **Spotify Premium** (Spotify's rule for developer apps) and about 2 minutes:

1. On your PC open [developer.spotify.com/dashboard](https://developer.spotify.com/dashboard) → **Create app**.
2. Name and description: anything (e.g. "PadDeck").
   Redirect URI: **`http://127.0.0.1:39872/callback`** → **Add**. Tick **Web API**, accept the terms, **Save**.
3. Copy the **Client ID** of the new app.
4. On the iPad, in the **Spotify-Playlists** widget (tab *Musik*), paste the Client ID → **Verbinden**.
5. A browser opens on your PC → log in to Spotify → **Agree**. Your playlists appear on the iPad.

The login is stored only on your PC (`spotify.json` next to the companion). It is valid for the token lifetime shown in your Spotify dashboard.

Everything else (now playing, play/pause, like, lyrics) works **without** this setup.

## Optional: soundboard via Potato Clips

The soundboard widget controls [Potato Clips](https://github.com/swulfen13/potato-clips), a soundboard for Windows, through its built-in remote control. In Potato Clips, enable the remote control (*Fernbedienung*) in the settings. The companion finds it automatically.

## Voice commands

PadDeck understands short English commands. Speech recognition runs **completely on your PC** ([whisper.cpp](https://github.com/ggerganov/whisper.cpp), model `base.en`) – no cloud, no account. The model (~140 MB) is downloaded once, the first time you use it, into a `models` folder next to the EXE.

Three ways to talk:

- **Hotkey** – **hold Ctrl+Alt+V** anywhere on the PC, speak, let go (push-to-talk). A short press instead listens hands-free until you stop talking.
- **Voice widget on the iPad** – it's in the default deck (or add *Sprachbefehl*): hold it while you speak, or tap it once for hands-free. On the iPad (plain `http://`) Safari doesn't allow the microphone, so the companion listens with the **PC mic** instead.
- **PC dashboard** – open **http://localhost:39871/pc** on the PC: mic button and the space bar as push-to-talk (uses the browser mic), a text box to type commands, recent results, plus the QR code for the iPad.

Examples: `next song` · `pause` · `play` · `volume up` · `volume 30` · `spotify to 50 percent` · `mute discord` · `mute my mic` · `open discord` · `switch to chrome` · `play my gaming playlist` · `shuffle chill` · `like this song` · `take a screenshot` · `lock the pc` · `next desktop` · `play sound airhorn` (soundboard).

On purpose there is **no** shutdown, restart or "end process" by voice. Recognition is fixed patterns, not an AI agent, so a command only ever does what you'd expect. You can start sentences with "hey deck" but don't have to.

### Your assistant on the taskbar

The companion puts a small character on your taskbar (bottom right). **Hold it** and speak – same as Ctrl+Alt+V. It shows what it heard and what it did in a speech bubble, dozes off when you don't need it, and hides while a game or video runs fullscreen. Right-click opens its settings.

In the PC dashboard (`/pc`) you can set:

- **Look** – Blob, Robo, Kitty or Orb, plus a colour
- **Name** – also the activation word: *"Hey Nova, next song"*. Optional and experimental: **listen for the name** all the time (keeps the PC mic open; every sentence is checked locally, costs a little CPU while you talk)
- **Taskbar** – show/hide, left/center/right
- **Who thinks** – local with **Ollama** (default, nothing leaves your PC), **OpenAI-compatible** (OpenAI, Groq, OpenRouter, LM Studio …) or **Anthropic**. API keys are stored encrypted for your Windows account (DPAPI) and are never sent to the iPad. Speech recognition always stays local; with an API provider only sentences that no fixed command understands are sent, together with app, playlist and song names.

Settings can only be changed from the PC itself (localhost), not from the iPad.

### Local assistant (optional)

With [Ollama](https://ollama.com) installed, PadDeck also understands free sentences and questions, still completely local:

```
ollama pull qwen3.5:4b
```

Then things like *"make discord a bit quieter and play something chill"*, *"it's way too loud"*, *"put my chill playlist on shuffle and like this song"* or *"what song is this?"* work. The fixed commands above stay the fast path; only when none of them matches does PadDeck ask the model. The model can only pick from PadDeck's own actions (volume, mute, media, apps, playlists, sounds, screenshot, lock, desktops) – every action goes through the same command parser, so it can't shut down the PC or close programs either. The PC dashboard shows whether the assistant is ready.

Other model: `PADDECK_ASSISTANT_MODEL` (e.g. `qwen3.5:9b`), other Ollama address: `PADDECK_OLLAMA_URL`.

To use another speech model, set `PADDECK_WHISPER_MODEL` (e.g. `small.en` = more accurate, slower; `tiny.en` = faster).

## Lyrics

Lyrics come from [LRCLIB](https://lrclib.net), a free, community-run database of time-synced lyrics. The iPad loads them directly. Not every song is in there; songs with word-level timing light up word by word, others line by line. Use **– / +** in the widget if they run early or late.

## Troubleshooting

| Problem | Fix |
|---|---|
| iPad can't open the page | Same Wi-Fi? Allow the companion in the Windows firewall (*private networks*). Use the link the companion prints – its IP is marked with `<- diese aufs iPad`; don't use IPs marked *virtuell* (Hyper-V, VirtualBox, VPN adapters). |
| "Falscher Verbindungscode" | Use the code from the companion window. To get a new code, delete `paddeck-token.txt` next to the companion. |
| Page shows "Diese Companion wurde ohne Web-App gebaut" | You built the companion yourself without building the web app first – see [Build from source](#build-from-source), or use the EXE from the release. |
| Screen turns off | See *Keep the screen on* above. |
| Music gets quiet with a Bluetooth headset | Windows switches Bluetooth headsets to "hands-free" mode when an app uses their microphone. Pick another microphone (widget *Mikrofon wählen*). |
| Spotify: "Kein Spotify-Gerät aktiv" | Open Spotify on the PC once, then try again. |
| Spotify: 403 | Premium needed, or your account isn't in the app's *User Management* (only for apps created by someone else). |

## How it works

```
iPad / any browser                         PadDeck Companion (Windows, Rust) – one port, 39871
  web app (Expo / React Native Web)  ──►   HTTP: serves the web app (embedded in the EXE)
  widgets, layout editor, lyrics     ◄──►  WebSocket: audio (WASAPI), media (SMTC), windows & keys (Win32),
                                           system stats, Start menu launcher, Spotify Web API, Potato Clips
```

- **`app/`** – the dashboard (Expo SDK 58, TypeScript). The same code runs as a **web app** (embedded in the companion) and as a native app in **Expo Go**. Widgets live in `app/src/widgets/`.
- **`companion/`** – the Windows companion (Rust). One file per area: `web.rs` (serves the web app), `system.rs` (audio, windows, keys), `media.rs`, `stats.rs`, `launcher.rs`, `spotify.rs`, `potato.rs`.
- **`docs/PROTOCOL.md`** – all messages between app and companion.

### Security

- The companion only answers clients that send the 6-digit code.
- Traffic is **not encrypted** (plain WebSocket inside your local network). Only use PadDeck in networks you trust, and don't forward the port to the internet.
- The companion can press keys, start programs and end processes on your PC – that's the point – so keep the code to yourself.
- The PC dashboard (`/pc`) shows the code, so it only answers requests from the PC itself (`localhost`), never from the network.
- Voice: audio is only recorded after you press the hotkey or button, processed in memory on your PC, and never stored or sent anywhere.

## Build from source

```powershell
# 1. Web app (needs Node.js LTS: https://nodejs.org)
cd app
npm install
npx expo export --platform web     # -> app/dist, gets embedded into the companion

# 2. Companion (needs Rust: https://rustup.rs)
cd ../companion
cargo run --release
# with voice commands (also needs CMake and LLVM/Clang):
cargo run --release --features voice
```

### Native app via Expo Go (for development)

You can also run the dashboard as a native app: install **Expo Go** on the iPad, then run `start.bat` (starts the companion and `npx expo start`) and scan the QR code from the Expo window. In the app, enter IP, port and code from the companion window. Expo Go keeps the screen on by itself.

Checks: `cargo test`, `cargo clippy` (companion) and `npx tsc --noEmit`, `npx expo lint` (app).

## Roadmap

- HTTPS on the local network (keeps the screen on, installable as PWA)
- Auto-switch tabs when a game or app is in focus
- Macros (several actions on one button)
- English UI
- App Store / TestFlight build

Ideas and pull requests are welcome!

## License

[MIT](LICENSE)

---

## Auf Deutsch

PadDeck macht dein iPad zum Stream Deck für deinen Windows-PC – direkt im Browser: Mixer, Musik mit Karaoke-Lyrics, Spotify-Playlists, Tastenkombis, Task-Manager, Programme starten – alles als Widgets, die du selbst anordnest.

**So startest du:**

1. **`PadDeck-Companion.exe`** aus dem [neuesten Release](https://github.com/swulfen13/paddeck/releases/latest) herunterladen und doppelklicken. Fragt Windows nach der Firewall: *Private Netzwerke* erlauben.
2. Im Fenster stehen ein **Link** und ein **QR-Code**. Den QR-Code mit der **iPad-Kamera** scannen (oder den Link in Safari eintippen).
3. PadDeck öffnet sich und ist verbunden. Fertig – kein App Store, kein Expo, kein Node nötig.

Tipp: In Safari **Teilen → Zum Home-Bildschirm** – dann startet PadDeck wie eine App im Vollbild. Damit das Display an bleibt: *Einstellungen → Anzeige & Helligkeit → Automatische Sperre → Nie*.

**Sprachbefehle (Englisch):** Am PC **Strg+Alt+V** gedrückt halten, sprechen, loslassen (Push-to-Talk) – z. B. *„next song“*, *„spotify to 40“* oder *„open discord“* sagen – oder auf dem iPad die Leiste *Sprachbefehl* halten (nimmt dann übers PC-Mikro auf). Kurz tippen statt halten = freihändig, hört auf, wenn du still bist. Die Erkennung läuft komplett lokal auf deinem PC; das Sprachmodell (~140 MB) lädt beim ersten Mal. Mit [Ollama](https://ollama.com) und `ollama pull qwen3.5:4b` versteht PadDeck zusätzlich freie Sätze und Fragen (*„make discord quieter and play something chill“*) – ebenfalls lokal. Am PC gibt es dazu ein Dashboard: **http://localhost:39871/pc** (QR-Code fürs iPad, Mikro-Knopf, Befehle eintippen).

Spotify-Playlists und Soundboard sind optional – Anleitung siehe oben ([Spotify](#optional-spotify-playlists), [Potato Clips](#optional-soundboard-via-potato-clips)).
