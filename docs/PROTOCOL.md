# PadDeck protocol

The app and the companion talk JSON over a WebSocket (`ws://<pc-ip>:39871`, port configurable with the environment variable `PADDECK_PORT`). On the same port, plain HTTP requests get the web app (`http://<pc-ip>:39871/?code=123456` – the `code` parameter pre-fills the pairing code).

## Connecting

1. The app connects and sends `{"type":"hello","token":"123456","device":"iPad"}` within 5 seconds.
2. Wrong code: `{"type":"error","message":"Falscher Verbindungscode"}`, then the connection closes.
3. Right code: `{"type":"welcome","pc":"DESKTOP-…","version":"0.6.0"}`, followed by the latest state of every kind below.

## Companion → app

| `type` | When | Content |
|---|---|---|
| `state` | ~every 0.7 s while something plays | `media`: `{title, artist, album, app, playing, durationMs, positionMs}` or `null` |
| `cover` | on song change | `{key, mime, data}` – album art as base64; `key` = `title|artist|album` |
| `audio` | on change, up to ~12×/s | `master` `{volume, muted, peak}`, `mic` `{muted}`, `apps` `[{id, name, volume, muted, peak}]`, `outputs` / `inputs` `[{id, name, default}]` |
| `windows` | every second on change | `apps` `[{id, name, title}]`, `focused` |
| `stats` | every 2 s | `cpu`, `cores`, `memUsed`, `memTotal` (MB), `uptime` (s), `processes` `[{id, name, cpu, memory, count, killable}]` |
| `launcher` | on start, then on change (checked every minute) | `items` `[{id, name, folder}]` from the Start menu |
| `soundboard` | on change | `available`, `hint`, `sounds` `[{id, name, color, folder, fav, playing}]`, `voice`, `recording` |
| `spotify` | on change | `status` (`setup`/`login`/`ready`/`error`), `message`, `clientId`, `authUrl`, `playlists` `[{uri, name, image, tracks, owner}]` |

| `voice` | on change | `available` (false = built without voice), `status` (`off`/`needsModel`/`downloading`/`loading`/`idle`/`listening`/`thinking`/`error`), `progress` 0–1, `heard`, `say`, `ok`, `hotkey`, `mic`, `error`, `assistant` (Ollama model name when the local assistant is ready, else null), `assistantHint` (e.g. `ollama pull qwen3.5:4b` when Ollama runs but the model is missing) |
| `clients` | on connect/disconnect | `devices` `[{addr, name}]` |
| `assistantSettings` | on start/change | `name`, `look`, `color`, `buddy`, `position`, `wake`, `provider`, `model`, `defaultModel`, `baseUrl`, `defaultBaseUrl`, `hasKey` (the key itself is never sent), `looks` |

Volumes and peaks are `0.0`–`1.0`.

## App → companion

Every command is `{"type":"cmd","action":"…", …}`.

| `action` | Extra fields |
|---|---|
| `media.playPause`, `media.next`, `media.previous` | – |
| `audio.setVolume` | `target` (`"master"` or app id like `"spotify"`), `value` 0–1 |
| `audio.toggleMute` | `target` |
| `audio.setOutput`, `audio.setInput` | `target` = device id |
| `mic.toggleMute` | – |
| `window.focus` | `target` = app id |
| `keys.send` | `combo`, e.g. `"ctrl+shift+m"`, `"win+ctrl+left"`, `"f13"` |
| `app.launch` | `target` = launcher item id |
| `process.kill` | `target` = process group id (protected system processes are refused) |
| `power.lock`, `power.monitorOff`, `power.sleep`, `power.restart`, `power.shutdown` | – |
| `spotify.like` | – (presses Spotify's own Alt+Shift+B shortcut) |
| `spotify.connect` | `target` = Client ID |
| `spotify.play` | `target` = playlist URI, `value` 1 = shuffle |
| `spotify.refresh`, `spotify.disconnect` | – |
| `soundboard.play` | `target` = sound id |
| `soundboard.stop`, `soundboard.random`, `soundboard.clip`, `soundboard.voiceToggle` | – |
| `voice.listen` | – record with the **PC** microphone until a short silence (again while recording = stop) |
| `voice.hold` / `voice.release` | – push-to-talk with the PC mic: record from `hold` until `release`. A release within 350 ms counts as a tap and falls back to `voice.listen` behaviour |
| `assistant.settings` | `settings` = object with any of `name`, `look`, `color`, `buddy`, `position`, `wake`, `provider`, `model`, `baseUrl`, `apiKey` (`"-"` deletes it). **Only accepted from 127.0.0.1/::1** |
| `voice.download` | – download/load the speech model now |
| `voice.text` | `target` = English command or question as text (skips speech recognition; falls back to the local assistant if no fixed command matches) |

**Voice from the device:** a **binary** WebSocket message is treated as a voice recording: 16 kHz, mono, signed 16-bit little-endian PCM, max 15 s. The answer comes as a `voice` message.

## Local endpoints (PC only)

`GET /local/info.json` (code, PC name, pairing URL, IPs) and `GET /local/qr.svg` only answer when the request comes from `127.0.0.1`/`::1` **and** the `Host` header is `localhost`, `127.0.0.1` or `[::1]` (protects against DNS rebinding). Used by the PC dashboard at `/pc`.

## Key names for `keys.send`

`ctrl`, `shift`, `alt`, `win`, `a`–`z`, `0`–`9`, `f1`–`f24`, `esc`, `tab`, `space`, `enter`, `backspace`, `delete`, `insert`, `home`, `end`, `pageup`, `pagedown`, `left`, `right`, `up`, `down`, `printscreen`, `pause`, `volumeup`, `volumedown`, `volumemute`, `medianext`, `mediaprev`, `mediastop`, `mediaplaypause`.
