import type Ionicons from '@expo/vector-icons/Ionicons';

import { WidgetType } from '../layout';

type IconName = keyof typeof Ionicons.glyphMap;

/** Beschreibung aller Widgets (ohne Darstellung – die steckt in registry.tsx). */
export type WidgetSpec = {
  name: string;
  description: string;
  icon: IconName;
  /** Größe beim Hinzufügen (Rasterfelder) */
  size: [number, number];
  /** kleinste erlaubte Größe */
  min: [number, number];
  /** hat ein Zahnrad im Bearbeiten-Modus */
  configurable?: boolean;
};

export const SPECS: Record<WidgetType, WidgetSpec> = {
  voice: {
    name: 'Sprachbefehl',
    description: 'Befehl sagen, z. B. „next song“ oder „Spotify to 50“',
    icon: 'mic-circle',
    size: [2, 2],
    min: [1, 1],
  },
  key: {
    name: 'Taste',
    description: 'Tastenkombi oder Aktion auf Knopfdruck',
    icon: 'keypad-outline',
    size: [1, 1],
    min: [1, 1],
    configurable: true,
  },
  nowPlaying: {
    name: 'Läuft gerade',
    description: 'Cover, Titel, Play/Pause, Song liken',
    icon: 'musical-notes-outline',
    size: [3, 2],
    min: [2, 2],
  },
  lyrics: {
    name: 'Lyrics',
    description: 'Karaoke-Songtext, leuchtet Wort für Wort',
    icon: 'mic-outline',
    size: [4, 4],
    min: [2, 2],
  },
  mixer: {
    name: 'Mixer',
    description: 'Lautstärke pro App mit Pegel',
    icon: 'options-outline',
    size: [4, 4],
    min: [2, 3],
  },
  appFader: {
    name: 'Einzel-Fader',
    description: 'Ein Fader für eine feste App, z. B. Spotify',
    icon: 'reorder-four-outline',
    size: [1, 3],
    min: [1, 3],
    configurable: true,
  },
  mic: {
    name: 'Mikro stumm',
    description: 'Windows-Mikrofon an/aus',
    icon: 'mic-off-outline',
    size: [1, 1],
    min: [1, 1],
  },
  micSelect: {
    name: 'Mikrofon wählen',
    description: 'Zwischen Mikros umschalten',
    icon: 'mic-circle-outline',
    size: [3, 3],
    min: [2, 2],
  },
  output: {
    name: 'Ausgabegerät',
    description: 'Kopfhörer, Lautsprecher … umschalten',
    icon: 'headset-outline',
    size: [3, 3],
    min: [2, 2],
  },
  focus: {
    name: 'Fokus-Leiste',
    description: 'Offene Programme nach vorne holen',
    icon: 'albums-outline',
    size: [4, 2],
    min: [2, 2],
  },
  soundboard: {
    name: 'Soundboard',
    description: 'Sounds aus Potato Clips',
    icon: 'happy-outline',
    size: [4, 4],
    min: [2, 2],
  },
  monitor: {
    name: 'Auslastung',
    description: 'CPU mit Verlauf, RAM',
    icon: 'pulse-outline',
    size: [3, 3],
    min: [2, 2],
  },
  processes: {
    name: 'Prozesse',
    description: 'Task-Manager mit Beenden',
    icon: 'list-outline',
    size: [4, 5],
    min: [3, 3],
  },
  desktops: {
    name: 'Virtuelle Desktops',
    description: 'Wechseln, neu, schließen',
    icon: 'copy-outline',
    size: [3, 2],
    min: [2, 2],
  },
  launcher: {
    name: 'Programme starten',
    description: 'Startmenü mit Suche und Favoriten',
    icon: 'rocket-outline',
    size: [5, 5],
    min: [3, 3],
  },
  power: {
    name: 'PC an/aus',
    description: 'Sperren, Bildschirm aus, Neustart …',
    icon: 'power-outline',
    size: [2, 4],
    min: [1, 3],
  },
  playlists: {
    name: 'Spotify-Playlists',
    description: 'Deine Playlists mit Cover – antippen spielt ab',
    icon: 'albums-outline',
    size: [4, 4],
    min: [2, 2],
  },
  playlist: {
    name: 'Playlist-Taste',
    description: 'Eine feste Playlist auf Knopfdruck',
    icon: 'disc-outline',
    size: [2, 2],
    min: [1, 1],
    configurable: true,
  },
  appSlider: {
    name: 'Einzel-Regler',
    description: 'Waagerechter Lautstärke-Regler für eine App',
    icon: 'remove-outline',
    size: [3, 1],
    min: [2, 1],
    configurable: true,
  },
  appMute: {
    name: 'App stumm',
    description: 'Eine App mit einem Tipp stumm schalten',
    icon: 'volume-mute-outline',
    size: [1, 1],
    min: [1, 1],
    configurable: true,
  },
  volumeStep: {
    name: 'Lauter / Leiser',
    description: '+/– 5 % für eine App oder alles',
    icon: 'swap-vertical-outline',
    size: [1, 2],
    min: [1, 1],
    configurable: true,
  },
  appButton: {
    name: 'Programm-Taste',
    description: 'Ein bestimmtes Programm oder Spiel starten',
    icon: 'apps-outline',
    size: [1, 1],
    min: [1, 1],
    configurable: true,
  },
  soundTile: {
    name: 'Sound-Taste',
    description: 'Ein einzelner Sound aus Potato Clips',
    icon: 'happy-outline',
    size: [1, 1],
    min: [1, 1],
    configurable: true,
  },
  outputToggle: {
    name: 'Ausgabe-Umschalter',
    description: 'Mit einem Tipp zwischen zwei Geräten wechseln',
    icon: 'repeat-outline',
    size: [1, 1],
    min: [1, 1],
    configurable: true,
  },
  clock: {
    name: 'Uhr',
    description: 'Uhrzeit und Datum',
    icon: 'time-outline',
    size: [2, 1],
    min: [1, 1],
  },
  timer: {
    name: 'Timer',
    description: 'Countdown mit 1–60 Minuten',
    icon: 'stopwatch-outline',
    size: [2, 3],
    min: [2, 2],
  },
  cpuMini: {
    name: 'CPU / RAM klein',
    description: 'Auslastung als Zahl',
    icon: 'speedometer-outline',
    size: [2, 1],
    min: [1, 1],
  },
};

export const WIDGET_ORDER: WidgetType[] = [
  'key',
  'voice',
  'appButton',
  'playlists',
  'playlist',
  'nowPlaying',
  'lyrics',
  'mixer',
  'appFader',
  'appSlider',
  'appMute',
  'volumeStep',
  'mic',
  'micSelect',
  'output',
  'outputToggle',
  'soundboard',
  'soundTile',
  'focus',
  'monitor',
  'cpuMini',
  'processes',
  'desktops',
  'launcher',
  'power',
  'clock',
  'timer',
];
