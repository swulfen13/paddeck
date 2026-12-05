import { load } from 'js-yaml';

import { MediaState } from './protocol';

/**
 * Lyrics von LRCLIB (lrclib.net) – freie Datenbank mit zeitgesteuerten Songtexten.
 * Bevorzugt Wort-für-Wort-Timing ("lyricsfile"), sonst Zeilen-Timing (LRC), sonst nur Text.
 */

export type LyricWord = { start: number; text: string };
export type LyricLine = { start: number; end: number; text: string; words: LyricWord[] | null };

export type Lyrics =
  | { kind: 'synced'; lines: LyricLine[]; wordSync: boolean }
  | { kind: 'plain'; text: string }
  | { kind: 'instrumental' }
  | { kind: 'none' };

type LrclibRecord = {
  trackName?: string;
  artistName?: string;
  duration?: number;
  instrumental?: boolean;
  plainLyrics?: string | null;
  syncedLyrics?: string | null;
  lyricsfile?: string | null;
  hasWordSync?: boolean;
};

const API = 'https://lrclib.net/api';
const HEADERS = { 'Lrclib-Client': 'PadDeck (iPad Stream Deck)' };

const cache = new Map<string, Lyrics>();

/** "Song (feat. X) - Extended Version" -> "Song" – für die Suche, falls der genaue Titel fehlt. */
export function cleanTitle(title: string) {
  return title
    .replace(/\s*[([]\s*(feat|ft|with)\.?\s[^)\]]*[)\]]/gi, '')
    .replace(/\s+-\s+.*(version|remaster(ed)?|edit|mix|live|mono|stereo).*$/i, '')
    .trim();
}

// ───────────────────────── Parser ─────────────────────────

/** LRC: "[01:02.34]Text" (auch mehrere Zeitstempel pro Zeile). */
export function parseLrc(lrc: string): LyricLine[] {
  const entries: { start: number; text: string }[] = [];
  for (const raw of lrc.split(/\r?\n/)) {
    const stamps = [...raw.matchAll(/\[(\d+):(\d+(?:[.:]\d+)?)\]/g)];
    if (stamps.length === 0) continue;
    const text = raw.replace(/\[[^\]]*\]/g, '').trim();
    for (const m of stamps) {
      const start = (Number(m[1]) * 60 + Number(m[2].replace(':', '.'))) * 1000;
      if (Number.isFinite(start)) entries.push({ start: Math.round(start), text });
    }
  }
  entries.sort((a, b) => a.start - b.start);
  return entries.map((e, i) => ({
    start: e.start,
    end: entries[i + 1]?.start ?? e.start + 5000,
    text: e.text,
    words: null,
  }));
}

type YamlLine = { text?: unknown; start_ms?: unknown; end_ms?: unknown; words?: unknown };

/** LRCLIB-"lyricsfile" (YAML) mit Zeilen und – wenn vorhanden – einzelnen Wörtern. */
export function parseLyricsfile(yaml: string): LyricLine[] | null {
  let doc: unknown;
  try {
    doc = load(yaml);
  } catch {
    return null;
  }
  const lines = (doc as { lines?: YamlLine[] } | null)?.lines;
  if (!Array.isArray(lines) || lines.length === 0) return null;
  const out: LyricLine[] = [];
  for (const l of lines) {
    const start = Number(l.start_ms);
    if (!Number.isFinite(start)) continue;
    const words = Array.isArray(l.words)
      ? (l.words as { text?: unknown; start_ms?: unknown }[])
          .map((w) => ({ start: Number(w.start_ms), text: String(w.text ?? '') }))
          .filter((w) => Number.isFinite(w.start))
      : null;
    out.push({
      start,
      end: Number.isFinite(Number(l.end_ms)) ? Number(l.end_ms) : start + 5000,
      text: String(l.text ?? '').trim(),
      words: words && words.length > 0 ? words : null,
    });
  }
  out.sort((a, b) => a.start - b.start);
  // Ende fehlt oder überlappt: bis zur nächsten Zeile
  out.forEach((l, i) => {
    const next = out[i + 1]?.start;
    if (next !== undefined && (l.end <= l.start || l.end > next)) l.end = next;
  });
  return out.length ? out : null;
}

function toLyrics(r: LrclibRecord): Lyrics {
  if (r.instrumental) return { kind: 'instrumental' };
  if (r.lyricsfile) {
    const lines = parseLyricsfile(r.lyricsfile);
    if (lines) return { kind: 'synced', lines, wordSync: lines.some((l) => l.words) };
  }
  if (r.syncedLyrics) {
    const lines = parseLrc(r.syncedLyrics);
    if (lines.length) return { kind: 'synced', lines, wordSync: false };
  }
  if (r.plainLyrics) return { kind: 'plain', text: r.plainLyrics };
  return { kind: 'none' };
}

// ───────────────────────── Laden ─────────────────────────

async function getJson<T>(url: string): Promise<T | null> {
  const res = await fetch(url, { headers: HEADERS });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`LRCLIB ${res.status}`);
  return (await res.json()) as T;
}

const rank = (r: LrclibRecord) => (r.lyricsfile ? 3 : 0) + (r.hasWordSync ? 2 : 0) + (r.syncedLyrics ? 4 : 0);

export async function fetchLyrics(media: MediaState): Promise<Lyrics> {
  const key = `${media.title}|${media.artist}`;
  const cached = cache.get(key);
  if (cached) return cached;

  const durationSec = media.durationMs > 0 ? Math.round(media.durationMs / 1000) : undefined;
  let found: LrclibRecord | null = null;

  // 1. Exakter Treffer
  const exact = new URLSearchParams({ track_name: media.title, artist_name: media.artist });
  if (media.album) exact.set('album_name', media.album);
  if (durationSec) exact.set('duration', String(durationSec));
  found = await getJson<LrclibRecord>(`${API}/get?${exact}`);

  // 2. Suche mit bereinigtem Titel, bester Treffer mit passender Länge
  if (!found || (!found.syncedLyrics && !found.instrumental)) {
    const q = new URLSearchParams({ track_name: cleanTitle(media.title), artist_name: media.artist });
    const results = (await getJson<LrclibRecord[]>(`${API}/search?${q}`)) ?? [];
    const close = results.filter((r) => !durationSec || !r.duration || Math.abs(r.duration - durationSec) <= 3);
    const pool = close.length ? close : results;
    pool.sort((a, b) => rank(b) - rank(a));
    if (pool[0] && (rank(pool[0]) > rank(found ?? {}) || !found)) found = pool[0];
  }

  const lyrics = found ? toLyrics(found) : { kind: 'none' as const };
  cache.set(key, lyrics);
  return lyrics;
}

/**
 * Wann jedes Wort einer Zeile dran ist. Mit echtem Wort-Timing exakt, sonst geschätzt:
 * die Zeilendauer wird nach Buchstaben auf die Wörter verteilt.
 */
export function wordTimings(line: LyricLine): LyricWord[] {
  if (line.words) return line.words;
  const parts = line.text.split(/(\s+)/).filter((p) => p.length > 0);
  const letters = parts.reduce((n, p) => n + (p.trim() ? p.length : 0), 0) || 1;
  // Am Zeilenende wird oft gehalten: nur ~85 % der Zeit fürs Singen nutzen.
  const singing = Math.max(300, (line.end - line.start) * 0.85);
  let t = line.start;
  return parts.map((p) => {
    const w = { start: t, text: p };
    if (p.trim()) t += (p.length / letters) * singing;
    return w;
  });
}

/** Index der Zeile, die bei `pos` dran ist (-1 = vor der ersten Zeile). */
export function currentLine(lines: LyricLine[], pos: number) {
  let lo = 0;
  let hi = lines.length - 1;
  let found = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (lines[mid].start <= pos) {
      found = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return found;
}
