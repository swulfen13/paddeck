# PadDeck – turn your iPad into a Stream Deck for your PC

PadDeck is a free, open-source Stream Deck alternative: an **iPad app** (Expo / React Native) talks over your Wi-Fi to a small **Windows companion** that controls your PC.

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
| **Extras** | Clock, timer |

Everything is a widget: tap **Bearbeiten** (edit), then move, resize, add, delete and configure widgets, and create, rename and reorder tabs. The layout is saved on the iPad.

## Requirements

- **Windows 10 or 11** PC
- **iPad** (iPhone works too, but the layout is made for an iPad in landscape)
- Both on the **same Wi-Fi / network**
- On the PC: [Node.js](https://nodejs.org) (LTS) – only needed to start the app with Expo
- On the iPad: **Expo Go** from the App Store

## Quick start (about 5 minutes)

### 1. Get the files

Download this repository: **Code → Download ZIP** and unpack it (or `git clone https://github.com/swulfen13/paddeck.git`).

### 2. Get the companion for your PC

Download **`PadDeck-Companion.exe`** from the [latest release](https://github.com/swulfen13/paddeck/releases/latest) and put it into the unpacked folder (next to `start.bat`).

> No Rust needed. If you prefer to build it yourself: install [Rust](https://rustup.rs) – `start.bat` then builds it automatically.

### 3. Start everything

Double-click **`start.bat`**. Two windows open:

- **PadDeck Companion** – shows your **IP**, **port** and a **6-digit code**.
  If Windows asks about the firewall, allow access for **private networks**.
- **Expo** – installs the app packages the first time, then shows a **QR code**.

### 4. Open the app on the iPad

Open the **camera** on your iPad and scan the QR code – it opens in **Expo Go**.

### 5. Connect

Enter the **IP**, **port** and **code** from the companion window → **Verbinden**. Done!

The iPad remembers the connection and reconnects automatically next time.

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

## Lyrics

Lyrics come from [LRCLIB](https://lrclib.net), a free, community-run database of time-synced lyrics. The iPad loads them directly. Not every song is in there; songs with word-level timing light up word by word, others line by line. Use **– / +** in the widget if they run early or late.

## Troubleshooting

| Problem | Fix |
|---|---|
| iPad can't connect | Same Wi-Fi? Allow the companion in the Windows firewall (*private networks*). Use the IP the companion marks with `<- diese aufs iPad`, not one marked *virtuell* (Hyper-V, VirtualBox, VPN adapters). |
| "Falscher Verbindungscode" | Use the code from the companion window. To get a new code, delete `paddeck-token.txt` next to the companion. |
| Expo Go says the project is incompatible | Update Expo Go from the App Store (this project uses Expo SDK 58). |
| QR code doesn't open | iPad and PC must be in the same network. In the Expo window press `s` to switch the connection type, or start with `npx expo start --tunnel`. |
| Music gets quiet with a Bluetooth headset | Windows switches Bluetooth headsets to "hands-free" mode when an app uses their microphone. Pick another microphone (widget *Mikrofon wählen*). |
| Spotify: "Kein Spotify-Gerät aktiv" | Open Spotify on the PC once, then try again. |
| Spotify: 403 | Premium needed, or your account isn't in the app's *User Management* (only for apps created by someone else). |

## How it works

```
iPad (Expo app)  ──  WebSocket over your LAN (JSON)  ──  PadDeck Companion (Windows, Rust)
  widgets, layout editor, lyrics                            audio sessions (WASAPI), media (SMTC),
                                                            windows & keys (Win32), system stats,
                                                            Start menu launcher, Spotify Web API,
                                                            Potato Clips bridge
```

- **`app/`** – the iPad app (Expo SDK 58, TypeScript). Widgets live in `app/src/widgets/`.
- **`companion/`** – the Windows companion (Rust). One file per area: `system.rs` (audio, windows, keys), `media.rs`, `stats.rs`, `launcher.rs`, `spotify.rs`, `potato.rs`.
- **`docs/PROTOCOL.md`** – all messages between app and companion.

### Security

- The companion only answers clients that send the 6-digit code.
- Traffic is **not encrypted** (plain WebSocket inside your local network). Only use PadDeck in networks you trust, and don't forward the port to the internet.
- The companion can press keys, start programs and end processes on your PC – that's the point – so keep the code to yourself.

## Build from source

```powershell
# Companion (needs Rust: https://rustup.rs)
cd companion
cargo run --release

# App
cd app
npm install
npx expo start
```

Checks: `cargo test`, `cargo clippy` (companion) and `npx tsc --noEmit`, `npx expo lint` (app).

## Roadmap

- Pairing via QR code and automatic discovery (needs an Expo dev build)
- Auto-switch tabs when a game or app is in focus
- Macros (several actions on one button)
- English UI
- App Store / TestFlight build

Ideas and pull requests are welcome!

## License

[MIT](LICENSE)

---

## Auf Deutsch

PadDeck macht dein iPad zum Stream Deck für deinen Windows-PC: Mixer, Musik mit Karaoke-Lyrics, Spotify-Playlists, Tastenkombis, Task-Manager, Programme starten – alles als Widgets, die du selbst anordnest.

**So startest du:**

1. Repo als ZIP herunterladen und entpacken.
2. **`PadDeck-Companion.exe`** aus dem [neuesten Release](https://github.com/swulfen13/paddeck/releases/latest) in den Ordner legen.
3. [Node.js](https://nodejs.org) installieren (falls noch nicht da) und **`start.bat`** doppelklicken. Fragt Windows nach der Firewall: *Private Netzwerke* erlauben.
4. Auf dem iPad **Expo Go** aus dem App Store installieren und den QR-Code mit der Kamera scannen.
5. **IP, Port und Code** aus dem Companion-Fenster eingeben → **Verbinden**.

Spotify-Playlists und Soundboard sind optional – Anleitung siehe oben ([Spotify](#optional-spotify-playlists), [Potato Clips](#optional-soundboard-via-potato-clips)).
