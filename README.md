<p align="center">
  <img src="docs/logo.png" width="128" alt="PadDeck Logo">
</p>

<h1 align="center">PadDeck</h1>

<p align="center">
  Dein iPad als Stream Deck für den Windows-PC – mit Mixer, Musik, Karaoke-Lyrics, Sprachbefehlen
  und einem kleinen Assistenten, der auf deiner Taskleiste sitzt.
</p>

<p align="center">
  <a href="../../releases/latest"><b>⬇ Download (Windows-Installer)</b></a>
  &nbsp;·&nbsp;
  <a href="#in-english">English</a>
</p>

![Das Deck auf dem iPad](docs/deck.png)

## Was kann es?

- **Kein App Store nötig.** Das iPad öffnet PadDeck einfach in Safari – QR-Code scannen, fertig. Geht auch mit
  jedem anderen Tablet oder Handy.
- **Mixer.** Ein Regler pro App (Spotify, Discord, Spiel, Browser …) mit Live-Pegel, dazu Gesamtlautstärke,
  Stummschalten, Ausgabe wechseln (Kopfhörer ↔ Lautsprecher) und Mikro wählen.
- **Musik.** Was gerade läuft, mit Cover, Play/Pause/Skip und „Song liken“ – für Spotify, Browser und alles,
  was Windows in seinem Medien-Fenster zeigt.
- **Karaoke-Lyrics.** Der Songtext läuft mit, das gerade gesungene Wort leuchtet auf.
- **Spotify-Playlists** direkt antippen und abspielen (optional, [Anleitung](#spotify-playlists-optional)).
- **Tasten & Aktionen.** Jede Tastenkombi auf einen Knopf (Discord stumm/taub, Screenshot, `Strg+Shift+M` …),
  virtuelle Desktops wechseln.
- **Apps.** Offene Fenster in den Vordergrund holen, Programme und Spiele aus dem Startmenü starten.
- **System.** CPU-Verlauf, RAM, Task-Manager mit „Beenden“, Sperren, Bildschirm aus, Energiesparen.
- **Soundboard.** Sounds aus [Potato Clips](https://github.com/swulfen13/potato-clips) abspielen (optional).
- **Alles Widgets.** Auf **Bearbeiten** tippen, dann verschieben, größer ziehen, neue Widgets und Tabs anlegen.
- **Sprachbefehle.** `Strg+Alt+Leertaste` halten und z. B. *„next song“*, *„spotify to 40“* oder *„mute discord“* sagen.
  Die Erkennung läuft **komplett auf deinem PC**, ohne Cloud und ohne Konto.
- **Assistent mit Figur.** Ein kleiner Kerl sitzt auf deiner Taskleiste. Halt ihn gedrückt und sprich, er zeigt
  in einer Sprechblase, was er gemacht hat. Vier Looks, eigener Name („Hey Nova, …“), auf Wunsch mit lokaler KI
  für freie Sätze wie *„make discord quieter and play something chill“*.
- **PC-Dashboard** im Browser am PC: QR-Code fürs iPad, Sprachbefehle eintippen, Assistent einstellen.

<p align="center">
  <img src="docs/buddy.png" width="560" alt="Der Assistent auf der Taskleiste">
</p>

## Installieren

1. Neueste **`PadDeck-Setup-x.y.z.exe`** von der [Releases-Seite](../../releases/latest) laden und starten.
   Es werden **keine Administratorrechte** gebraucht.
2. Windows zeigt eventuell **„Der Computer wurde durch Windows geschützt“**, weil das Programm nicht signiert ist.
   Dann auf **Weitere Informationen → Trotzdem ausführen** klicken.
3. Nach der Installation öffnet sich das **PC-Dashboard** im Browser, mit einem **QR-Code**.
4. Fragt Windows nach der **Firewall**: **Private Netzwerke** erlauben (sonst findet das iPad den PC nicht).

PadDeck läuft danach im Hintergrund: unten rechts im **Infobereich** (neben der Uhr) ist das PadDeck-Symbol.
Klick drauf öffnet das Dashboard, Rechtsklick zeigt *Figur ausblenden* und *Beenden*. Beim Installieren kannst
du „Mit Windows starten“ anhaken, dann ist PadDeck immer da.

> Lieber ohne Installation? **`PadDeck.exe`** aus dem Release laden und doppelklicken – geht genauso.

## iPad verbinden

1. iPad und PC müssen im **selben WLAN** sein.
2. Den **QR-Code** aus dem PC-Dashboard mit der **iPad-Kamera** scannen. (Dashboard wieder öffnen:
   Klick aufs PadDeck-Symbol neben der Uhr, oder im Browser `http://localhost:39871/pc`.)
3. PadDeck öffnet sich in Safari und ist verbunden. Fertig.

**Wie eine App:** In Safari **Teilen → Zum Home-Bildschirm**. Dann startet PadDeck im Vollbild und ist sofort
verbunden.

**Bildschirm bleibt an:** Das darf eine Webseite übers WLAN leider nicht selbst einschalten. Stell am iPad
*Einstellungen → Anzeige & Helligkeit → Automatische Sperre → Nie*, solange du PadDeck benutzt.

![Musik mit Karaoke-Lyrics](docs/musik.png)

## Sprachbefehle

Gesprochen wird **Englisch**. Beim ersten Mal lädt PadDeck das Sprachmodell (~140 MB), danach geht alles offline.

| So sprichst du | |
|---|---|
| `Strg+Alt+Leertaste` **halten**, sprechen, loslassen | überall am PC, auch im Spiel |
| `Strg+Alt+Leertaste` **kurz drücken** | hört zu, bis du still bist |
| Die **Figur** auf der Taskleiste gedrückt halten | wie `Strg+Alt+Leertaste` |
| Leiste **Sprachbefehl** auf dem iPad halten | nimmt übers PC-Mikro auf |
| Im **PC-Dashboard** Leertaste halten oder Befehl eintippen | |

| Sagen | Passiert |
|---|---|
| „next song“ / „previous song“ / „pause“ / „play“ | Musik steuern |
| „volume up“ / „volume 30“ | Gesamtlautstärke |
| „spotify to 40“ / „discord down“ / „mute discord“ | einzelne Apps |
| „mute my mic“ | Windows-Mikro aus |
| „open steam“ / „switch to chrome“ | App starten oder nach vorn holen |
| „play my gaming playlist“ / „shuffle chill“ | Spotify-Playlist |
| „like this song“ | Song in Spotify liken |
| „take a screenshot“ / „lock the pc“ / „next desktop“ | System |
| „play sound airhorn“ | Sound aus Potato Clips |

Mit Namen geht's auch: *„Hey Nova, next song“*. Herunterfahren, Neustarten und Programme beenden gehen
**absichtlich nicht** per Stimme.

## Der Assistent

![PC-Dashboard](docs/dashboard.png)

Im PC-Dashboard (`http://localhost:39871/pc`, oder Rechtsklick auf die Figur) stellst du ein:

- **Aussehen:** Blob, Robo, Kitty oder Orb, dazu eine Farbe.
- **Name:** gleichzeitig das Wort zum Aktivieren („Hey Nova, …“). Optional und experimentell: **dauerhaft auf
  den Namen hören** – dann bleibt das PC-Mikro an und jeder Satz wird lokal geprüft (kostet etwas CPU, während du
  redest).
- **Taskleiste:** Figur an/aus, links, Mitte oder rechts. Bei Spielen und Videos im Vollbild versteckt sie sich.
- **Wer denkt mit?** Für freie Sätze und Fragen (*„it's way too loud“*, *„what song is this?“*):
  - **Lokal mit [Ollama](https://ollama.com)** (empfohlen, nichts verlässt deinen PC): Ollama installieren, dann im
    Terminal `ollama pull qwen3.5:4b`.
  - **OpenAI-kompatibel** (OpenAI, Groq, OpenRouter, LM Studio) oder **Anthropic** mit eigenem API-Schlüssel.
    Der Schlüssel wird für dein Windows-Konto verschlüsselt gespeichert und nie ans iPad geschickt.

Feste Befehle wie „next song“ laufen immer sofort und ohne KI. Nur wenn keiner passt, fragt PadDeck das Modell –
und das darf nur PadDeck-Aktionen auslösen, also nichts, was die festen Befehle nicht auch können.

## Spotify-Playlists (optional)

Playlists vom iPad aus starten geht über die offizielle Spotify-Schnittstelle. Dafür brauchst du **Spotify
Premium** (Regel von Spotify) und einmalig zwei Minuten:

1. Am PC [developer.spotify.com/dashboard](https://developer.spotify.com/dashboard) öffnen → **Create app**.
2. Name und Beschreibung: egal (z. B. „PadDeck“).
   Redirect URI: **`http://127.0.0.1:39872/callback`** → **Add**. **Web API** anhaken, Bedingungen akzeptieren,
   **Save**.
3. Die **Client ID** der neuen App kopieren.
4. Auf dem iPad im Widget **Spotify-Playlists** (Tab *Musik*) die Client ID einfügen → **Verbinden**.
5. Am PC öffnet sich der Browser → bei Spotify anmelden → **Zustimmen**. Die Playlists erscheinen auf dem iPad.

Alles andere (läuft gerade, Play/Pause, Liken, Lyrics) geht **ohne** diese Einrichtung.

## Soundboard mit Potato Clips (optional)

Das Soundboard-Widget steuert [Potato Clips](https://github.com/swulfen13/potato-clips). In Potato Clips unter
*Einstellungen → Fernbedienung* einschalten – PadDeck findet es dann von selbst.

## Probleme?

| Problem | Lösung |
|---|---|
| iPad findet den PC nicht | Gleiches WLAN? In der Windows-Firewall PadDeck für **private Netzwerke** erlauben. Den QR-Code aus dem Dashboard nehmen; Adressen von VPN, Hyper-V oder VirtualBox gehen nicht. |
| „Falscher Verbindungscode“ | Den Code aus dem PC-Dashboard nehmen. Neuen Code: `paddeck-token.txt` im PadDeck-Ordner löschen und PadDeck neu starten. |
| Figur ist weg | Klick aufs PadDeck-Symbol neben der Uhr → *Figur zeigen*. Braucht WebView2 (in Windows 10/11 normalerweise drin). |
| `Strg+Alt+Leertaste` geht nicht | Ein anderes Programm benutzt die Kombi schon. Dann die Figur oder das iPad zum Sprechen nehmen. Läuft ein Spiel als Administrator, PadDeck auch als Administrator starten. |
| Sprachbefehle verstehen mich schlecht | Im Dashboard steht, welches Mikro benutzt wird – das Windows-Standardmikro. Nah ran und Englisch sprechen. |
| Musik wird leise mit Bluetooth-Headset | Windows schaltet das Headset in den „Freisprech“-Modus, wenn sein Mikro benutzt wird. Anderes Mikro wählen (Widget *Mikrofon wählen*). |
| Display geht aus | Siehe *Bildschirm bleibt an* oben. |
| Spotify: „Kein Spotify-Gerät aktiv“ | Spotify am PC einmal öffnen, dann nochmal. |
| Etwas anderes | PadDeck mit `PadDeck.exe --console` starten, dann siehst du, was passiert. Gerne ein [Issue](../../issues) aufmachen. |

## Sicherheit & Privatsphäre

- Das iPad muss den 6-stelligen Code kennen, sonst passiert nichts.
- Die Verbindung im WLAN ist **nicht verschlüsselt**. PadDeck nur in Netzen benutzen, denen du vertraust, und den
  Port nicht ins Internet freigeben.
- Das PC-Dashboard und die Assistent-Einstellungen gehen **nur am PC selbst**, nie vom iPad oder aus dem Netz.
- Sprache wird nur aufgenommen, wenn du drückst (oder „auf den Namen hören“ an ist), im Speicher verarbeitet und
  nirgends gespeichert. Keine Konten, kein Tracking.

---

## Für Entwickler

```
iPad / Browser                             PadDeck (Windows, Rust) – ein Port: 39871
  Web-App (Expo / React Native Web)  ──►   HTTP: liefert die Web-App aus (steckt in der EXE)
  Widgets, Layout-Editor, Lyrics     ◄──►  WebSocket: Audio (WASAPI), Medien (SMTC), Fenster & Tasten (Win32),
                                           System, Startmenü, Spotify, Potato Clips, Sprache (whisper.cpp),
                                           Assistent (Ollama / OpenAI-kompatibel / Anthropic)
  Figur auf der Taskleiste (WebView2) ◄──► dieselbe WebSocket-Verbindung
```

- **`app/`** – Dashboard (Expo SDK 58, TypeScript). Läuft als Web-App in der Companion und als native App in
  Expo Go. Widgets in `app/src/widgets/`, PC-Dashboard in `app/src/PcScreen.tsx`, Figur in `app/public/buddy.html`.
- **`companion/`** – das Windows-Programm (Rust), eine Datei pro Bereich (siehe `companion/README.md`).
- **`docs/PROTOCOL.md`** – alle Nachrichten zwischen App und Companion.
- **`packaging/installer.iss`** – der Installer (Inno Setup). Ein Tag `v*` baut Installer + EXE und legt ein
  Release an.

### Selbst bauen

```powershell
# 1. Web-App (Node.js LTS: https://nodejs.org)
cd app
npm install
npx expo export --platform web     # -> app/dist, wird in die EXE eingebaut

# 2. Companion (Rust: https://rustup.rs)
cd ../companion
cargo run --release                          # nur Deck
cargo run --release --features voice,buddy   # mit Sprache, Figur und Tray (braucht CMake + LLVM/Clang)
```

Prüfen: `cargo test`, `cargo clippy` (Companion) und `npx tsc --noEmit`, `npx expo lint` (App).
Native App zum Entwickeln: Expo Go aufs iPad, `start.bat` ausführen, QR-Code aus dem Expo-Fenster scannen.

### Ideen

HTTPS im WLAN (dann bleibt das Display an und das iPad-Mikro geht), Tabs automatisch wechseln je nach Spiel,
Makros, Antworten mit Stimme, englische Oberfläche. Pull Requests willkommen!

## Lizenz

[MIT](LICENSE)

---

## In English

PadDeck turns your iPad into a Stream Deck for your Windows PC – right in Safari, no app store. Mixer per app,
now playing with karaoke lyrics, Spotify playlists, key combos, task manager, app launcher, local voice commands
(*"next song"*, *"spotify to 40"*) and a little assistant character that sits on your taskbar.

1. Download **`PadDeck-Setup-x.y.z.exe`** from the [latest release](../../releases/latest) and run it (no admin
   needed; SmartScreen: *More info → Run anyway*). Allow the firewall prompt for **private networks**.
2. The PC dashboard opens with a **QR code** – scan it with your iPad's camera. Done.
3. Tip: Safari **Share → Add to Home Screen**.

Voice: hold **Ctrl+Alt+Space** (or the character on the taskbar) and speak English. Recognition runs locally
(whisper.cpp). For free sentences and questions, install [Ollama](https://ollama.com) and run
`ollama pull qwen3.5:4b`, or add an OpenAI-compatible / Anthropic API key in the dashboard. The app UI is in
German for now.
