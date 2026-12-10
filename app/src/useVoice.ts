import { useCallback, useEffect, useRef, useState } from 'react';

import { Command, VoiceState } from './protocol';
import { Recording, canUseDeviceMic, recordCommand } from './voiceCapture';

/** Ab so langem Drücken gilt es als Halten (Push-to-Talk) */
const HOLD_MS = 350;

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

  // Push-to-Talk: halten = aufnehmen bis Loslassen, kurz tippen = bis Ruhe ist
  const [holding, setHolding] = useState(false);
  const held = useRef(false);
  const pressedAt = useRef(0);
  const ignoreRelease = useRef(false);
  const viaPc = useRef(false);
  const stopWhenStarted = useRef(false);

  const pressIn = useCallback(async () => {
    ignoreRelease.current = false;
    if (!voice?.available) {
      ignoreRelease.current = true;
      return;
    }
    if (voice.status === 'needsModel' || voice.status === 'error') {
      send({ action: 'voice.download' });
      if (voice.status === 'needsModel') {
        ignoreRelease.current = true;
        return;
      }
    }
    if (rec.current) {
      // läuft schon: drücken = fertig
      rec.current.stop();
      ignoreRelease.current = true;
      return;
    }
    held.current = true;
    setHolding(true);
    pressedAt.current = Date.now();
    stopWhenStarted.current = false;
    viaPc.current = !deviceMic;
    if (!deviceMic) {
      send({ action: 'voice.hold' }); // läuft am PC schon eine Aufnahme: beendet sie
      return;
    }
    try {
      setMicError(null);
      const r = await recordCommand(
        (l) => setLevel(l),
        () => held.current,
      );
      rec.current = r;
      setRecording(true);
      if (stopWhenStarted.current) r.stop();
      const pcm = await r.result;
      if (pcm.byteLength > 0) sendAudio(pcm);
    } catch {
      setMicError('Kein Zugriff aufs Mikrofon – nutze das PC-Mikro');
      viaPc.current = true;
      send({ action: held.current ? 'voice.hold' : 'voice.listen' });
    } finally {
      rec.current = null;
      setRecording(false);
      setLevel(0);
    }
  }, [voice, deviceMic, send, sendAudio]);

  const pressOut = useCallback(() => {
    if (ignoreRelease.current) {
      ignoreRelease.current = false;
      return;
    }
    const long = Date.now() - pressedAt.current >= HOLD_MS;
    held.current = false;
    setHolding(false);
    if (viaPc.current) {
      send({ action: 'voice.release' });
    } else if (long) {
      if (rec.current) rec.current.stop();
      else stopWhenStarted.current = true;
    }
  }, [send]);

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
      label = holding ? 'Ich höre zu … loslassen zum Senden' : 'Ich höre zu …';
      break;
    case 'thinking':
      label = 'Verstehe …';
      break;
    case 'error':
      label = voice?.error ?? 'Fehler';
      break;
    default:
      label = deviceMic ? 'Halten und sprechen' : 'Halten und ins PC-Mikro sprechen';
  }

  return { pressIn, pressOut, status, busy, label, level, deviceMic, micError, recording, holding };
}
