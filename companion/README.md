# PadDeck Companion (Windows)

The PC side of PadDeck: a small console program that controls your PC for the iPad app. See the [main README](../README.md) for the full setup.

## Run

Easiest: download `PadDeck-Companion.exe` from the [latest release](https://github.com/swulfen13/paddeck/releases/latest) and double-click it.

From source (needs [Rust](https://rustup.rs)):

```powershell
cargo run --release
```

The window shows your **IP**, **port** (39871) and a **6-digit code** – enter them in the app. Allow the firewall prompt for **private networks**.

- Other port: `$env:PADDECK_PORT=40000; .\PadDeck-Companion.exe`
- New code: delete `paddeck-token.txt` next to the EXE.
- Forget the Spotify login: delete `spotify.json` next to the EXE.

## Modules

| File | Area |
|---|---|
| `main.rs` | WebSocket server, pairing code, routing of commands |
| `system.rs` | Audio (master, per app, mic, devices), windows & focus, key combos |
| `media.rs` | Now playing, position, album art, play/pause/skip (SMTC) |
| `stats.rs` | CPU, RAM, processes, end process |
| `launcher.rs` | Start menu programs, power actions |
| `spotify.rs` | Spotify Web API (PKCE login, playlists, playback) |
| `potato.rs` | Bridge to the Potato Clips soundboard |
| `keys.rs` | Key combo parser |

Protocol: [`docs/PROTOCOL.md`](../docs/PROTOCOL.md). Tests: `cargo test`.
