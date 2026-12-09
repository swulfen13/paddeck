import { useCallback, useEffect, useRef, useState } from 'react';

import { Command, VoiceState } from './protocol';
import { Recording, canUseDeviceMic, recordCommand } from './voiceCapture';

type Companion = {
  voice: VoiceState | null;
  send: (cmd: Command) => boolean;
  sendAudio: (pcm: ArrayBuffer) => boolean;
};

/**
 * Ein Knopf für Sprachbefehle: nimmt mit dem Mikro dieses Geräts auf, wenn der Browser es
 * erlaubt, sonst hört die Companion mit dem PC-Mikrofon zu.
 */
export function useVoice({ voice, send, sendAudio }: Companion) {
  const [recording, setRecording] = useState(false);
  const [level, setLevel] = useState(0);
  const [micError, setMicError] = useState<string | null>(null);
  const rec = useRef<Recording | null>(null);
  const deviceMic = canUseDeviceMic();

  useEffect(() => () => rec.current?.stop(), []);

  const listen = useCallback(async () => {
    if (!voice?.available) return;
    if (voice.status === 'needsModel' || voice.status === 'error') {
      send({ action: 'voice.download' });
      if (voice.status === 'needsModel') return;
    }
    if (rec.current) {
      rec.current.stop();
      return;
    }
    if (!deviceMic) {
      send({ action: 'voice.listen' }); // läuft schon eine Aufnahme: beendet sie
      return;
    }
    try {
      setMicError(null);
      const r = await recordCommand((l) => setLevel(l));
      rec.current = r;
      setRecording(true);
      const pcm = await r.result;
      if (pcm.byteLength > 0) sendAudio(pcm);
    } catch {
      setMicError('Kein Zugriff aufs Mikrofon – nutze das PC-Mikro');
      send({ action: 'voice.listen' });
    } finally {
      rec.current = null;
      setRecording(false);
      setLevel(0);
    }
  }, [voice, deviceMic, send, sendAudio]);

  const status = recording ? 'listening' : (voice?.status ?? 'off');
  const busy = status === 'listening' || status === 'thinking' || status === 'loading' || status === 'downloading';

  let label: string;
  switch (status) {
    case 'off':
      label = voice ? 'Sprachsteuerung nicht eingebaut' : 'Nicht verbunden';
      break;
    case 'needsModel':
      label = 'Sprachmodell laden (~140 MB)';
      break;
    case 'downloading':
      label = `Lade Sprachmodell … ${Math.round((voice?.progress ?? 0) * 100)} %`;
      break;
    case 'loading':
      label = 'Starte Spracherkennung …';
      break;
    case 'listening':
      label = 'Ich höre zu …';
      break;
    case 'thinking':
      label = 'Verstehe …';
      break;
    case 'error':
      label = voice?.error ?? 'Fehler';
      break;
    default:
      label = deviceMic ? 'Tippen und sprechen' : 'Tippen und ins PC-Mikro sprechen';
  }

  return { listen, status, busy, label, level, deviceMic, micError, recording };
}
