import AsyncStorage from '@react-native-async-storage/async-storage';

/** Raster auf jedem Tab: 8 Spalten × 6 Zeilen. */
export const COLS = 8;
export const ROWS = 6;

export type WidgetType =
  | 'mixer'
  | 'appFader'
  | 'nowPlaying'
  | 'lyrics'
  | 'mic'
  | 'micSelect'
  | 'output'
  | 'key'
  | 'focus'
  | 'soundboard'
  | 'monitor'
  | 'processes'
  | 'desktops'
  | 'launcher'
  | 'power'
  | 'playlists'
  | 'playlist'
  | 'appSlider'
  | 'appMute'
  | 'volumeStep'
  | 'appButton'
  | 'soundTile'
  | 'clock'
  | 'timer'
  | 'cpuMini'
  | 'outputToggle'
  | 'voice';

/** Einstellungen eines Widgets (nur manche Typen nutzen sie). */
export type WidgetConfig = {
  label?: string;
  sub?: string;
  icon?: string;
  /** Tastenkombi, z. B. "ctrl+shift+m" */
  combo?: string;
  /** Sonderaktion statt Tastenkombi, z. B. "spotify.like" */
  action?: string;
  /** Ziel: App-ID ("spotify"), Playlist-URI, Programm-ID, Sound-ID oder Gerät */
  target?: string;
  /** zweites Ziel (z. B. zweites Ausgabegerät beim Umschalter) */
  targetB?: string;
  /** Name des zweiten Ziels */
  labelB?: string;
  /** Playlist zufällig abspielen */
  shuffle?: boolean;
  /** Bild (z. B. Playlist-Cover) */
  image?: string;
};

export type Widget = {
  id: string;
  type: WidgetType;
  x: number;
  y: number;
  w: number;
  h: number;
  config?: WidgetConfig;
};

export type Tab = { id: string; name: string; widgets: Widget[] };

export type Layout = { version: 1; tabs: Tab[] };

export type Rect = { x: number; y: number; w: number; h: number };

let counter = 0;
export const newId = (prefix: string) => `${prefix}-${Date.now().toString(36)}-${(counter++).toString(36)}`;

export function overlaps(a: Rect, b: Rect) {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

export function insideGrid(r: Rect) {
  return r.x >= 0 && r.y >= 0 && r.w >= 1 && r.h >= 1 && r.x + r.w <= COLS && r.y + r.h <= ROWS;
}

/** Passt `rect` auf den Tab, ohne andere Widgets (außer `ignoreId`) zu überdecken? */
export function fits(tab: Tab, rect: Rect, ignoreId?: string) {
  return insideGrid(rect) && tab.widgets.every((w) => w.id === ignoreId || !overlaps(w, rect));
}

/** Erster freier Platz für ein Widget dieser Größe (zeilenweise von oben links), sonst null. */
export function findFreeSpot(tab: Tab, w: number, h: number): Rect | null {
  for (let y = 0; y + h <= ROWS; y++) {
    for (let x = 0; x + w <= COLS; x++) {
      const r = { x, y, w, h };
      if (fits(tab, r)) return r;
    }
  }
  return null;
}

// ───────────────────────── Standard-Layout ─────────────────────────

const key = (x: number, y: number, config: WidgetConfig): Widget => ({
  id: newId('key'),
  type: 'key',
  x,
  y,
  w: 1,
  h: 1,
  config,
});

const at = (type: WidgetType, x: number, y: number, w: number, h: number, config?: WidgetConfig): Widget => ({
  id: newId(type),
  type,
  x,
  y,
  w,
  h,
  config,
});

export function defaultLayout(): Layout {
  return {
    version: 1,
    tabs: [
      {
        id: newId('tab'),
        name: 'Deck',
        widgets: [
          at('mixer', 0, 0, 4, 4),
          at('nowPlaying', 4, 0, 3, 2),
          at('mic', 7, 0, 1, 1),
          at('key', 7, 1, 1, 1, {
            label: 'Discord stumm',
            sub: 'Strg+Shift+M',
            icon: 'logo-discord',
            combo: 'ctrl+shift+m',
          }),
          at('focus', 4, 2, 4, 2),
          key(0, 4, { label: 'Discord taub', sub: 'Strg+Shift+D', icon: 'headset-outline', combo: 'ctrl+shift+d' }),
          key(1, 4, { label: 'Screenshot', sub: 'Bereich', icon: 'crop-outline', combo: 'win+shift+s' }),
          key(2, 4, { label: 'Desktop', sub: 'alles minimieren', icon: 'desktop-outline', combo: 'win+d' }),
          key(3, 4, { label: 'Explorer', sub: 'Dateien', icon: 'folder-open-outline', combo: 'win+e' }),
          key(4, 4, {
            label: 'Task-Manager',
            sub: 'Strg+Shift+Esc',
            icon: 'speedometer-outline',
            combo: 'ctrl+shift+esc',
          }),
          key(5, 4, { label: 'Letzte App', sub: 'Alt+Tab', icon: 'swap-horizontal-outline', combo: 'alt+tab' }),
          key(6, 4, { label: 'Song liken', sub: 'Spotify', icon: 'heart-outline', action: 'spotify.like' }),
          key(7, 4, { label: 'Übersicht', sub: 'Win+Tab', icon: 'grid-outline', combo: 'win+tab' }),
          at('voice', 0, 5, 8, 1),
        ],
      },
      {
        id: newId('tab'),
        name: 'Musik',
        widgets: [
          at('nowPlaying', 0, 0, 3, 2),
          at('playlists', 0, 2, 3, 4),
          at('lyrics', 3, 0, 5, 5),
          at('appSlider', 3, 5, 5, 1, { target: 'spotify' }),
        ],
      },
      {
        id: newId('tab'),
        name: 'Sound',
        widgets: [at('soundboard', 0, 0, 5, 6), at('output', 5, 0, 3, 3), at('micSelect', 5, 3, 3, 3)],
      },
      {
        id: newId('tab'),
        name: 'System',
        widgets: [at('monitor', 0, 0, 3, 4), at('desktops', 0, 4, 3, 2), at('processes', 3, 0, 5, 6)],
      },
      {
        id: newId('tab'),
        name: 'Start',
        widgets: [at('launcher', 0, 0, 6, 6), at('power', 6, 0, 2, 6)],
      },
    ],
  };
}

// ───────────────────────── Speichern ─────────────────────────

const STORAGE_KEY = 'paddeck.layout';

function isValid(l: unknown): l is Layout {
  const layout = l as Layout;
  return (
    !!layout &&
    layout.version === 1 &&
    Array.isArray(layout.tabs) &&
    layout.tabs.every((t) => typeof t.id === 'string' && typeof t.name === 'string' && Array.isArray(t.widgets))
  );
}

export async function loadLayout(): Promise<Layout> {
  try {
    const raw = await AsyncStorage.getItem(STORAGE_KEY);
    const parsed = raw ? JSON.parse(raw) : null;
    if (isValid(parsed) && parsed.tabs.length > 0) return parsed;
  } catch {
    // kaputt: Standard nehmen
  }
  return defaultLayout();
}

export async function saveLayout(layout: Layout): Promise<void> {
  await AsyncStorage.setItem(STORAGE_KEY, JSON.stringify(layout));
}
