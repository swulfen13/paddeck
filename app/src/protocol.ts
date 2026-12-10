// Nachrichten zwischen iPad und PC – muss zu companion/src/protocol.rs und system.rs passen.

export type MediaState = {
  title: string;
  artist: string;
  album: string;
  app: string;
  playing: boolean;
  /** Songlänge in ms (0 = unbekannt) */
  durationMs: number;
  /** Position in ms zum Zeitpunkt der Nachricht */
  positionMs: number;
};

/** Gleiche Formel wie companion/src/media.rs (track_key) – erkennt, zu welchem Song ein Cover gehört. */
export const trackKey = (m: MediaState) => `${m.title}|${m.artist}|${m.album}`;

export type Channel = { volume: number; muted: boolean; peak: number };

export type AppAudio = Channel & { id: string; name: string };

export type OutputDevice = { id: string; name: string; default: boolean };

export type AudioState = {
  master: Channel | null;
  mic: { muted: boolean } | null;
  apps: AppAudio[];
  outputs: OutputDevice[];
  inputs: OutputDevice[];
};

export type Sound = { id: string; name: string; color: string; folder: string; fav: boolean; playing: boolean };

export type SoundboardState = {
  /** false = Potato Clips läuft nicht oder die Fernbedienung ist aus */
  available: boolean;
  hint: string | null;
  sounds: Sound[];
  voice: { enabled: boolean; preset: string };
  recording: boolean;
};

export type WinApp = { id: string; name: string; title: string };

export type WindowsState = { apps: WinApp[]; focused: string | null };

export type ProcGroup = {
  id: string;
  name: string;
  /** Anteil an der ganzen CPU in Prozent */
  cpu: number;
  /** MB */
  memory: number;
  count: number;
  killable: boolean;
};

export type Stats = {
  cpu: number;
  cores: number;
  memUsed: number;
  memTotal: number;
  /** Sekunden seit dem Start */
  uptime: number;
  processes: ProcGroup[];
};

export type Playlist = { uri: string; name: string; image: string | null; tracks: number; owner: string };

export type SpotifyState = {
  /** setup = Client-ID fehlt, login = Anmeldung nötig/läuft, ready, error */
  status: 'setup' | 'login' | 'ready' | 'error';
  message: string | null;
  clientId: string | null;
  playlists: Playlist[];
};

export type LaunchItem = { id: string; name: string; folder: string };

export type VoiceStatus =
  | 'off'
  | 'needsModel'
  | 'downloading'
  | 'loading'
  | 'idle'
  | 'listening'
  | 'thinking'
  | 'error';

/** Sprachsteuerung in der Companion */
export type VoiceState = {
  /** false = Companion ohne Sprachsteuerung gebaut */
  available: boolean;
  status: VoiceStatus;
  progress: number | null;
  /** zuletzt erkannter Satz */
  heard: string | null;
  /** was daraufhin passiert ist */
  say: string | null;
  ok: boolean | null;
  hotkey: string | null;
  mic: string | null;
  error: string | null;
  /** Modell des lokalen Assistenten (Ollama), wenn er bereit ist */
  assistant?: string | null;
  /** Ollama läuft, Modell fehlt: dieser Befehl lädt es */
  assistantHint?: string | null;
  /** hört dauerhaft auf den Namen */
  wake?: boolean;
};

/** Einstellungen des Assistenten (ohne API-Schlüssel) */
export type AssistantSettings = {
  name: string;
  look: string;
  color: string;
  buddy: boolean;
  position: 'left' | 'center' | 'right';
  wake: boolean;
  provider: 'ollama' | 'openai' | 'anthropic';
  model: string;
  defaultModel: string;
  baseUrl: string;
  defaultBaseUrl: string;
  hasKey: boolean;
  looks: string[];
};

/** Änderungen (nur am PC selbst erlaubt). apiKey: neuer Schlüssel, "-" = löschen */
export type AssistantSettingsPatch = Partial<
  Pick<AssistantSettings, 'name' | 'look' | 'color' | 'buddy' | 'position' | 'wake' | 'provider' | 'model' | 'baseUrl'>
> & { apiKey?: string };

export type ConnectedDevice = { addr: string; name: string };

export type ServerMsg =
  | { type: 'welcome'; pc: string; version: string }
  | { type: 'error'; message: string }
  | { type: 'state'; media: MediaState | null }
  | ({ type: 'audio' } & AudioState)
  | ({ type: 'windows' } & WindowsState)
  | ({ type: 'stats' } & Stats)
  | { type: 'launcher'; items: LaunchItem[] }
  | ({ type: 'soundboard' } & SoundboardState)
  | { type: 'cover'; key: string; mime: string | null; data: string | null }
  | ({ type: 'spotify' } & SpotifyState)
  | ({ type: 'voice' } & VoiceState)
  | { type: 'clients'; devices: ConnectedDevice[] }
  | ({ type: 'assistantSettings' } & AssistantSettings);

/** Ein Befehl ans Companion. `target` ist "master" oder eine App-ID wie "spotify". */
export type Command =
  | { action: 'media.playPause' | 'media.next' | 'media.previous' }
  | { action: 'audio.setVolume'; target: string; value: number }
  | { action: 'audio.toggleMute'; target: string }
  | { action: 'mic.toggleMute' }
  | { action: 'window.focus'; target: string }
  | { action: 'keys.send'; combo: string }
  | { action: 'process.kill'; target: string }
  | { action: 'spotify.like' }
  | { action: 'spotify.connect'; target: string }
  | { action: 'spotify.play'; target: string; value: number }
  | { action: 'spotify.refresh' | 'spotify.disconnect' }
  | { action: 'audio.setOutput'; target: string }
  | { action: 'audio.setInput'; target: string }
  | { action: 'soundboard.play'; target: string }
  | { action: 'soundboard.stop' | 'soundboard.random' | 'soundboard.clip' | 'soundboard.voiceToggle' }
  | { action: 'app.launch'; target: string }
  | { action: 'voice.listen' | 'voice.hold' | 'voice.release' | 'voice.download' }
  | { action: 'voice.text'; target: string }
  | { action: 'assistant.settings'; settings: AssistantSettingsPatch }
  | { action: 'power.lock' | 'power.monitorOff' | 'power.sleep' | 'power.restart' | 'power.shutdown' };

export type ClientMsg = { type: 'hello'; token: string; device?: string } | ({ type: 'cmd' } & Command);

export function parseServerMsg(raw: unknown): ServerMsg | null {
  if (typeof raw !== 'string') return null;
  try {
    const msg = JSON.parse(raw);
    if (msg && typeof msg.type === 'string') return msg as ServerMsg;
  } catch {
    // ignorieren
  }
  return null;
}
