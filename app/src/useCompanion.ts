import { useCallback, useEffect, useRef, useState } from 'react';
import { AppState } from 'react-native';

import {
  AudioState,
  ClientMsg,
  Command,
  LaunchItem,
  MediaState,
  SoundboardState,
  SpotifyState,
  Stats,
  WindowsState,
  parseServerMsg,
} from './protocol';
import { ConnectionSettings } from './settings';

export type Status = 'connecting' | 'connected' | 'reconnecting' | 'rejected';

type CompanionState = {
  status: Status;
  pcName: string | null;
  media: MediaState | null;
  /** Wann (iPad-Uhr, ms) die letzte Medien-Nachricht ankam – für die Lyrics-Position */
  mediaReceivedAt: number;
  /** Albumcover des aktuellen Songs als data:-URI */
  cover: { key: string; uri: string | null } | null;
  audio: AudioState | null;
  windows: WindowsState | null;
  stats: Stats | null;
  /** CPU-Auslastung der letzten Minute (ein Wert alle 2 s), älteste zuerst */
  cpuHistory: number[];
  launcher: LaunchItem[];
  soundboard: SoundboardState | null;
  spotify: SpotifyState | null;
  error: string | null;
};

const CPU_HISTORY = 30;

const WELCOME_TIMEOUT_MS = 6000;
const RETRY_MIN_MS = 1000;
const RETRY_MAX_MS = 5000;

/** Hält die WebSocket-Verbindung zum PC und verbindet bei Abbruch neu. */
export function useCompanion(settings: ConnectionSettings) {
  const [state, setState] = useState<CompanionState>({
    status: 'connecting',
    pcName: null,
    media: null,
    mediaReceivedAt: 0,
    cover: null,
    audio: null,
    windows: null,
    stats: null,
    cpuHistory: [],
    launcher: [],
    soundboard: null,
    spotify: null,
    error: null,
  });
  const ws = useRef<WebSocket | null>(null);

  useEffect(() => {
    let stopped = false;
    let retryDelay = RETRY_MIN_MS;
    let retryTimer: ReturnType<typeof setTimeout> | undefined;
    let welcomeTimer: ReturnType<typeof setTimeout> | undefined;

    const connect = () => {
      if (stopped) return;
      const socket = new WebSocket(`ws://${settings.host}:${settings.port}`);
      ws.current = socket;
      let rejected = false;

      socket.onopen = () => {
        const hello: ClientMsg = { type: 'hello', token: settings.token, device: 'iPad' };
        socket.send(JSON.stringify(hello));
        welcomeTimer = setTimeout(() => socket.close(), WELCOME_TIMEOUT_MS);
      };

      socket.onmessage = (event) => {
        const msg = parseServerMsg(event.data);
        if (!msg) return;
        if (msg.type === 'welcome') {
          clearTimeout(welcomeTimer);
          retryDelay = RETRY_MIN_MS;
          setState((s) => ({ ...s, status: 'connected', pcName: msg.pc, error: null }));
        } else if (msg.type === 'state') {
          const receivedAt = Date.now();
          setState((s) => ({ ...s, media: msg.media, mediaReceivedAt: receivedAt }));
        } else if (msg.type === 'audio') {
          const { master, mic, apps, outputs, inputs } = msg;
          setState((s) => ({ ...s, audio: { master, mic, apps, outputs: outputs ?? [], inputs: inputs ?? [] } }));
        } else if (msg.type === 'windows') {
          const { apps, focused } = msg;
          setState((s) => ({ ...s, windows: { apps, focused } }));
        } else if (msg.type === 'stats') {
          const { cpu, cores, memUsed, memTotal, uptime, processes } = msg;
          setState((s) => ({
            ...s,
            stats: { cpu, cores, memUsed, memTotal, uptime, processes },
            cpuHistory: [...s.cpuHistory, cpu].slice(-CPU_HISTORY),
          }));
        } else if (msg.type === 'launcher') {
          const items = msg.items;
          setState((s) => ({ ...s, launcher: items }));
        } else if (msg.type === 'cover') {
          const uri = msg.data && msg.mime ? `data:${msg.mime};base64,${msg.data}` : null;
          const key = msg.key;
          // Ein leeres Cover ersetzt kein gutes für denselben Song.
          setState((s) => (!uri && s.cover?.key === key && s.cover.uri ? s : { ...s, cover: { key, uri } }));
        } else if (msg.type === 'spotify') {
          const { status, message, clientId, playlists } = msg;
          setState((s) => ({ ...s, spotify: { status, message, clientId, playlists } }));
        } else if (msg.type === 'soundboard') {
          const { available, hint, sounds, voice, recording } = msg;
          setState((s) => ({ ...s, soundboard: { available, hint, sounds, voice, recording } }));
        } else if (msg.type === 'error') {
          rejected = true;
          setState((s) => ({ ...s, status: 'rejected', error: msg.message }));
        }
      };

      socket.onerror = () => {
        // onclose kommt danach und kümmert sich ums Neuverbinden
      };

      socket.onclose = () => {
        clearTimeout(welcomeTimer);
        if (ws.current === socket) ws.current = null;
        if (stopped || rejected) return;
        setState((s) => ({ ...s, status: 'reconnecting' }));
        retryTimer = setTimeout(connect, retryDelay);
        retryDelay = Math.min(retryDelay * 2, RETRY_MAX_MS);
      };
    };

    connect();

    // Kommt die App aus dem Hintergrund zurück: sofort neu verbinden statt zu warten.
    const sub = AppState.addEventListener('change', (next) => {
      if (next === 'active' && !ws.current && !stopped) {
        clearTimeout(retryTimer);
        retryDelay = RETRY_MIN_MS;
        connect();
      }
    });

    return () => {
      stopped = true;
      sub.remove();
      clearTimeout(retryTimer);
      clearTimeout(welcomeTimer);
      ws.current?.close();
      ws.current = null;
    };
  }, [settings.host, settings.port, settings.token]);

  const send = useCallback((cmd: Command) => {
    const socket = ws.current;
    if (socket && socket.readyState === WebSocket.OPEN) {
      const msg: ClientMsg = { type: 'cmd', ...cmd };
      socket.send(JSON.stringify(msg));
      return true;
    }
    return false;
  }, []);

  return { ...state, send };
}
