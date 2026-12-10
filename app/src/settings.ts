import AsyncStorage from '@react-native-async-storage/async-storage';
import { Platform } from 'react-native';

export type ConnectionSettings = {
  host: string;
  port: number;
  token: string;
};

const KEY = 'paddeck.connection';
export const DEFAULT_PORT = 39871;

/** Ports des Expo-Entwicklungsservers – dort kommt die Seite nicht von der Companion. */
const DEV_PORTS = ['8081', '19006'];

/**
 * Web-Version: Die Seite kommt direkt von der Companion. Dann sind Adresse und Port
 * schon bekannt (die der Seite), und der Code kann im Link stehen: http://PC:39871/?code=123456
 */
export function webOrigin(): { host: string; port: number; token: string | null } | null {
  if (Platform.OS !== 'web' || typeof window === 'undefined') return null;
  const { hostname, port, protocol, search } = window.location;
  if (DEV_PORTS.includes(port)) return null;
  const code = new URLSearchParams(search).get('code');
  return {
    host: hostname,
    port: Number(port) || (protocol === 'https:' ? 443 : 80),
    token: code && /^\d{6}$/.test(code) ? code : null,
  };
}

export async function loadSettings(): Promise<ConnectionSettings | null> {
  const web = webOrigin();
  if (web) {
    // Adresse immer von der Seite; Code aus dem Link, sonst der zuletzt gespeicherte
    let token = web.token;
    if (!token) {
      try {
        token = JSON.parse((await AsyncStorage.getItem(KEY)) ?? 'null')?.token ?? null;
      } catch {
        token = null;
      }
    }
    return token ? { host: web.host, port: web.port, token } : null;
  }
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
