import AsyncStorage from '@react-native-async-storage/async-storage';

export type ConnectionSettings = {
  host: string;
  port: number;
  token: string;
};

const KEY = 'paddeck.connection';
export const DEFAULT_PORT = 39871;

export async function loadSettings(): Promise<ConnectionSettings | null> {
  try {
    const raw = await AsyncStorage.getItem(KEY);
    if (!raw) return null;
    const s = JSON.parse(raw);
    if (typeof s.host === 'string' && typeof s.token === 'string') {
      return { host: s.host, port: Number(s.port) || DEFAULT_PORT, token: s.token };
    }
  } catch {
    // kaputte Daten: neu eingeben lassen
  }
  return null;
}

export async function saveSettings(s: ConnectionSettings): Promise<void> {
  await AsyncStorage.setItem(KEY, JSON.stringify(s));
}

export async function clearSettings(): Promise<void> {
  await AsyncStorage.removeItem(KEY);
}

const FAVORITES_KEY = 'paddeck.favorites';

/** IDs der Programme, die auf der Start-Seite oben angepinnt sind. */
export async function loadFavorites(): Promise<string[]> {
  try {
    const raw = await AsyncStorage.getItem(FAVORITES_KEY);
    const list = raw ? JSON.parse(raw) : [];
    return Array.isArray(list) ? list.filter((x) => typeof x === 'string') : [];
  } catch {
    return [];
  }
}

export async function saveFavorites(ids: string[]): Promise<void> {
  await AsyncStorage.setItem(FAVORITES_KEY, JSON.stringify(ids));
}
