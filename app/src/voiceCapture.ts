import { Platform } from 'react-native';

/**
 * Sprachaufnahme mit dem Mikrofon des Geräts (nur Web).
 *
 * Browser geben das Mikrofon nur auf "sicheren" Seiten frei (https oder localhost).
 * Auf dem iPad läuft PadDeck über http://PC-IP – dort gibt es kein Mikro, und die
 * Sprachbefehle nutzen stattdessen das Mikrofon am PC ("voice.listen").
 */
export function canUseDeviceMic(): boolean {
  if (Platform.OS !== 'web' || typeof window === 'undefined') return false;
  return !!(window.isSecureContext && navigator.mediaDevices?.getUserMedia);
}

const TARGET_RATE = 16000;
const MAX_MS = 7000;
const MAX_HELD_MS = 15000;
const WAIT_FOR_SPEECH_MS = 4000;
const END_SILENCE_MS = 800;

export type Recording = {
  /** fertige Aufnahme: 16 kHz mono PCM16 (leer, wenn nichts gesagt wurde) */
  result: Promise<ArrayBuffer>;
  /** Aufnahme sofort beenden */
  stop: () => void;
};

/** Nimmt auf, bis nach dem Sprechen kurz Ruhe ist (oder `stop()` kommt). */
export async function recordCommand(
  onLevel?: (level: number) => void,
  /** true solange der Knopf gehalten wird: dann zählt nur das Loslassen (Push-to-Talk) */
  isHeld: () => boolean = () => false,
): Promise<Recording> {
  const stream = await navigator.mediaDevices.getUserMedia({
    audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true, autoGainControl: true },
  });
  const AudioCtx: typeof AudioContext = window.AudioContext ?? (window as any).webkitAudioContext;
  const ctx = new AudioCtx();
  const source = ctx.createMediaStreamSource(stream);
  // ScriptProcessor ist alt, läuft aber überall ohne extra Datei (AudioWorklet bräuchte eine)
  const proc = ctx.createScriptProcessor(4096, 1, 1);
  const chunks: Float32Array[] = [];
  const started = performance.now();
  let noise = 0;
  let speechAt = 0;
  let lastLoud = started;
  let stopped = false;
  let finish: () => void = () => {};
  const done = new Promise<void>((resolve) => (finish = resolve));

  proc.onaudioprocess = (e) => {
    if (stopped) return;
    const data = new Float32Array(e.inputBuffer.getChannelData(0));
    chunks.push(data);
    let sum = 0;
    for (const v of data) sum += v * v;
    const level = Math.sqrt(sum / data.length);
    onLevel?.(level);
    const now = performance.now();
    const elapsed = now - started;
    if (elapsed < 250) {
      noise = Math.max(noise, level);
      return;
    }
    const threshold = Math.max(noise * 2.5, 0.012);
    if (level > threshold) {
      lastLoud = now;
      if (!speechAt) speechAt = now;
    }
    const held = isHeld();
    const doneTalking = !held && speechAt && now - lastLoud >= END_SILENCE_MS;
    const nothing = !held && !speechAt && elapsed >= WAIT_FOR_SPEECH_MS;
    if (doneTalking || nothing || elapsed >= (held ? MAX_HELD_MS : MAX_MS)) stop();
  };
  source.connect(proc);
  proc.connect(ctx.destination);

  function stop() {
    if (stopped) return;
    stopped = true;
    finish();
  }

  const result = done.then(async () => {
    proc.disconnect();
    source.disconnect();
    stream.getTracks().forEach((t) => t.stop());
    const rate = ctx.sampleRate;
    await ctx.close().catch(() => {});
    if (!speechAt) return new ArrayBuffer(0);
    return toPcm16(chunks, rate);
  });
  return { result, stop };
}

/** Auf 16 kHz umrechnen (Mittelwert je Block) und in 16-Bit-Ganzzahlen wandeln. */
function toPcm16(chunks: Float32Array[], rate: number): ArrayBuffer {
  const total = chunks.reduce((n, c) => n + c.length, 0);
  const input = new Float32Array(total);
  let o = 0;
  for (const c of chunks) {
    input.set(c, o);
    o += c.length;
  }
  const ratio = rate / TARGET_RATE;
  const len = Math.floor(total / ratio);
  const out = new Int16Array(len);
  for (let i = 0; i < len; i++) {
    const from = Math.floor(i * ratio);
    const to = Math.min(total, Math.floor((i + 1) * ratio));
    let sum = 0;
    for (let j = from; j < to; j++) sum += input[j];
    const v = Math.max(-1, Math.min(1, sum / Math.max(1, to - from)));
    out[i] = v < 0 ? v * 0x8000 : v * 0x7fff;
  }
  return out.buffer;
}
