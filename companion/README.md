# PadDeck Companion (Windows)

The PC side of PadDeck: a small console program that controls your PC and serves the dashboard as a web app. See the [main README](../README.md) for the full setup.

## Run

Easiest: download `PadDeck-Companion.exe` from the [latest release](https://github.com/swulfen13/paddeck/releases/latest) and double-click it.

From source (needs [Rust](https://rustup.rs)):

```powershell
cargo run --release
```

The window shows a **link with your pairing code** and a **QR code** – open it on the iPad. Allow the firewall prompt for **private networks**.

To build it with the web app inside, run `npx expo export --platform web` in `../app` first (`build.rs` embeds `app/dist`; without it you get a page explaining this).

- Other port: `$env:PADDECK_PORT=40000; .\PadDeck-Companion.exe`
- New code: delete `paddeck-token.txt` next to the EXE.
- Forget the Spotify login: delete `spotify.json` next to the EXE.

## Modules

| File | Area |
|---|---|
| `main.rs` | Server (one port: web page or WebSocket), pairing code, routing of commands, banner with QR code |
| `web.rs` | Serves the embedded web app (`app/dist`) |
| `system.rs` | Audio (master, per app, mic, devices), windows & focus, key combos |
| `media.rs` | Now playing, position, album art, play/pause/skip (SMTC) |
| `stats.rs` | CPU, RAM, processes, end process |
| `launcher.rs` | Start menu programs, power actions |
| `spotify.rs` | Spotify Web API (PKCE login, playlists, playback) |
| `potato.rs` | Bridge to the Potato Clips soundboard |
| `keys.rs` | Key combo parser |
| `commands.rs` | English voice commands → PadDeck commands (patterns + fuzzy names, tested) |
| `settings.rs` | Assistant settings in `assistant.json` (API key encrypted with DPAPI on Windows) |
| `buddy.rs` | The character window on the taskbar (tao + WebView2) – only with `--features buddy` |
| `assistant.rs` | Optional local assistant: asks Ollama when no fixed command matches; its tool calls are turned back into fixed commands |
| `voice.rs` | Speech recognition (whisper.cpp), PC mic recording, Ctrl+Alt+Space hotkey – only with `--features voice` |

Protocol: [`docs/PROTOCOL.md`](../docs/PROTOCOL.md). Tests: `cargo test`.
