import Ionicons from '@expo/vector-icons/Ionicons';
import { useEffect, useRef, useState } from 'react';
import { ActivityIndicator, Image, Pressable, ScrollView, StyleSheet, Text, TextInput, View } from 'react-native';

import { AssistantSettingsCard } from './AssistantSettingsCard';
import { VoiceState } from './protocol';
import { ConnectionSettings } from './settings';
import { colors, radius } from './theme';
import { pressedStyle } from './ui';
import { useCompanion } from './useCompanion';
import { useVoice } from './useVoice';

/** Was /local/info.json liefert (nur am PC selbst abrufbar). */
type LocalInfo = {
  code: string;
  pc: string;
  port: number;
  version: string;
  url: string | null;
  ips: { ip: string; name: string; virtual: boolean }[];
  hotkey: string;
};

const EXAMPLES = [
  'next song',
  'pause',
  'spotify to 40',
  'volume up',
  'mute discord',
  'mute my mic',
  'open discord',
  'switch to chrome',
  'play my gaming playlist',
  'like this song',
  'take a screenshot',
  'next desktop',
];

/** Beispiele für den Assistenten (freie Sätze, nur wenn Ollama bereit ist) */
const ASK_EXAMPLES = [
  'make discord a bit quieter and play something chill',
  "it's way too loud",
  'what song is this?',
  "I'm going afk, lock everything",
  'how busy is my cpu?',
];

/**
 * PC-Dashboard unter http://localhost:39871/pc – läuft im Browser am PC.
 * Zeigt QR-Code und Code fürs iPad, die Sprachsteuerung und verbundene Geräte.
 */
export function PcScreen() {
  const [info, setInfo] = useState<LocalInfo | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    fetch('/local/info.json', { cache: 'no-store' })
      .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
      .then(setInfo)
      .catch(() => setFailed(true));
  }, []);

  if (failed) {
    return (
      <View style={styles.center}>
        <Ionicons name="lock-closed-outline" size={40} color={colors.textMute} />
        <Text style={styles.h2}>Das PC-Dashboard geht nur am PC selbst</Text>
        <Text style={styles.dim}>Öffne am PC im Browser: http://localhost:39871/pc</Text>
      </View>
    );
  }
  if (!info) return <ActivityIndicator color={colors.accent} style={{ flex: 1 }} />;
  const settings: ConnectionSettings = { host: window.location.hostname, port: info.port, token: info.code };
  return <Dashboard info={info} settings={settings} />;
}

/** Status des lokalen Assistenten (Ollama) */
function AssistantLine({ voice }: { voice: VoiceState }) {
  if (voice.assistant) {
    return (
      <Text style={styles.small}>
        <Text style={{ color: colors.accent }}>●</Text> Assistent bereit ({voice.assistant}) – versteht auch freie Sätze
        und Fragen
      </Text>
    );
  }
  if (voice.assistantHint) {
    return (
      <Text style={styles.small}>
        Assistent: Modell fehlt – im Terminal ausführen: <Text style={styles.kbd}>{voice.assistantHint}</Text>
      </Text>
    );
  }
  return (
    <Text style={styles.small}>
      Assistent aus – für freie Sätze Ollama installieren (ollama.com), dann{' '}
      <Text style={styles.kbd}>ollama pull qwen3.5:4b</Text>
    </Text>
  );
}

type HistoryItem = { heard: string; say: string; ok: boolean; at: number };

function Dashboard({ info, settings }: { info: LocalInfo; settings: ConnectionSettings }) {
  const companion = useCompanion(settings, 'PC-Dashboard');
  const v = useVoice(companion);
  const voice = companion.voice;
  const [typed, setTyped] = useState('');
  const [history, setHistory] = useState<HistoryItem[]>([]);
  const lastKey = useRef('');

  // Jede neue Antwort landet im Verlauf
  useEffect(() => {
    if (!voice?.say || voice.status !== 'idle') return;
    const key = `${voice.heard}|${voice.say}|${voice.ok}`;
    if (key === lastKey.current) return;
    lastKey.current = key;
    const item = { heard: voice.heard ?? '', say: voice.say, ok: !!voice.ok, at: Date.now() };
    setHistory((h) => [item, ...h].slice(0, 12));
  }, [voice]);

  // Leertaste halten = Push-to-Talk (nicht beim Tippen im Textfeld)
  const { pressIn, pressOut } = v;
  useEffect(() => {
    const typing = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      return !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable);
    };
    const down = (e: KeyboardEvent) => {
      if (e.code !== 'Space' || e.repeat || typing(e)) return;
      e.preventDefault();
      pressIn();
    };
    const up = (e: KeyboardEvent) => {
      if (e.code !== 'Space' || typing(e)) return;
      e.preventDefault();
      pressOut();
    };
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    return () => {
      window.removeEventListener('keydown', down);
      window.removeEventListener('keyup', up);
    };
  }, [pressIn, pressOut]);

  // Rechtsklick auf die Figur öffnet /pc#assistant: dorthin scrollen
  const hasSettings = !!companion.assistantSettings;
  useEffect(() => {
    if (hasSettings && window.location.hash === '#assistant') {
      setTimeout(() => document.getElementById('assistant')?.scrollIntoView({ behavior: 'smooth' }), 300);
    }
  }, [hasSettings]);

  const runTyped = () => {
    const t = typed.trim();
    if (!t) return;
    companion.send({ action: 'voice.text', target: t });
    lastKey.current = ''; // gleicher Satz zweimal = zweimal im Verlauf
    setTyped('');
  };

  const online = companion.status === 'connected';
  const others = companion.devices.filter((d) => d.name !== 'PC-Dashboard');
  const deckLink = `/?code=${info.code}`;

  return (
    <ScrollView style={{ flex: 1 }} contentContainerStyle={styles.page}>
      <View style={styles.header}>
        <View>
          <Text style={styles.brand}>
            PadDeck <Text style={{ color: colors.accent }}>PC</Text>
          </Text>
          <Text style={styles.dim}>
            {info.pc} · Companion v{info.version}
          </Text>
        </View>
        <View style={[styles.pill, { borderColor: online ? colors.accent : colors.warn }]}>
          <View style={[styles.dot, { backgroundColor: online ? colors.accent : colors.warn }]} />
          <Text style={styles.pillText}>{online ? 'läuft' : 'verbinde …'}</Text>
        </View>
      </View>

      <View style={styles.grid}>
        {/* iPad koppeln */}
        <View style={[styles.card, styles.narrow]}>
          <Text style={styles.cardTitle}>iPad verbinden</Text>
          <View style={styles.qrBox}>
            <Image source={{ uri: '/local/qr.svg' }} style={styles.qr} accessibilityLabel="QR-Code zum Koppeln" />
          </View>
          <Text style={styles.dim}>Mit der iPad-Kamera scannen oder in Safari öffnen:</Text>
          <Text selectable style={styles.mono}>
            {info.url ?? `http://<PC-IP>:${info.port}`}
          </Text>
          <View style={styles.codeRow}>
            <Text style={styles.dim}>Code</Text>
            <Text selectable style={styles.code}>
              {info.code}
            </Text>
          </View>
          {info.ips.length > 1 ? (
            <Text style={styles.small}>
              Andere Adressen: {info.ips.slice(1).map((i) => `${i.ip} (${i.name})`).join(', ')}
            </Text>
          ) : null}
        </View>

        {/* Sprachsteuerung */}
        <View style={[styles.card, styles.wide]}>
          <View style={styles.rowBetween}>
            <Text style={styles.cardTitle}>Sprachbefehle</Text>
            <Text style={styles.small}>Englisch · läuft komplett auf deinem PC</Text>
          </View>

          {!voice?.available ? (
            <Text style={styles.dim}>
              {voice
                ? 'Diese Companion wurde ohne Sprachsteuerung gebaut. Lade die neueste PadDeck-Companion.exe von GitHub.'
                : 'Warte auf die Companion …'}
            </Text>
          ) : (
            <>
              <View style={styles.voiceRow}>
                <Pressable
                  onPressIn={v.pressIn}
                  onPressOut={v.pressOut}
                  accessibilityRole="button"
                  accessibilityLabel="Sprachbefehl aufnehmen"
                  style={({ pressed }) => [
                    styles.micBtn,
                    v.status === 'listening' && { backgroundColor: colors.accent },
                    pressed && pressedStyle,
                  ]}
                >
                  <Ionicons
                    name={v.status === 'thinking' ? 'ellipsis-horizontal' : 'mic'}
                    size={44}
                    color={v.status === 'listening' ? colors.bg : colors.accent}
                  />
                </Pressable>
                <View style={{ flex: 1, gap: 6 }}>
                  <Text style={styles.h2}>{v.label}</Text>
                  {voice.status === 'downloading' ? (
                    <View style={styles.bar}>
                      <View style={[styles.barFill, { width: `${Math.round((voice.progress ?? 0) * 100)}%` }]} />
                    </View>
                  ) : null}
                  <Text style={styles.dim}>
                    Überall am PC: <Text style={styles.kbd}>{voice.hotkey ?? info.hotkey}</Text> halten und sprechen,
                    loslassen zum Senden. Kurz drücken = freihändig (hört auf, wenn du still bist). Hier auf der Seite
                    geht auch die <Text style={styles.kbd}>Leertaste</Text>.
                  </Text>
                  {voice.mic ? <Text style={styles.small}>Mikrofon: {voice.mic}</Text> : null}
                  <AssistantLine voice={voice} />
                  {v.micError ? <Text style={[styles.small, { color: colors.warn }]}>{v.micError}</Text> : null}
                </View>
              </View>

              <View style={styles.inputRow}>
                <TextInput
                  value={typed}
                  onChangeText={setTyped}
                  onSubmitEditing={runTyped}
                  placeholder={
                    voice.assistant
                      ? '…oder frei fragen, z. B. „make discord quieter and play something chill“'
                      : '…oder Befehl eintippen, z. B. „spotify to 40“'
                  }
                  placeholderTextColor={colors.textMute}
                  style={styles.input}
                  accessibilityLabel="Befehl eintippen"
                />
                <Pressable onPress={runTyped} style={({ pressed }) => [styles.goBtn, pressed && pressedStyle]}>
                  <Ionicons name="arrow-forward" size={20} color={colors.bg} />
                </Pressable>
              </View>

              <View style={styles.chips}>
                {EXAMPLES.map((e) => (
                  <Pressable
                    key={e}
                    onPress={() => setTyped(e)}
                    style={({ pressed }) => [styles.chip, pressed && pressedStyle]}
                  >
                    <Text style={styles.chipText}>{e}</Text>
                  </Pressable>
                ))}
              </View>

              {voice.assistant ? (
                <View style={{ gap: 8 }}>
                  <Text style={styles.small}>Frei fragen (Assistent)</Text>
                  <View style={styles.chips}>
                    {ASK_EXAMPLES.map((e) => (
                      <Pressable
                        key={e}
                        onPress={() => {
                          companion.send({ action: 'voice.text', target: e });
                          lastKey.current = '';
                        }}
                        style={({ pressed }) => [styles.chip, styles.askChip, pressed && pressedStyle]}
                      >
                        <Ionicons name="sparkles-outline" size={13} color={colors.accent} />
                        <Text style={styles.chipText}>{e}</Text>
                      </Pressable>
                    ))}
                  </View>
                </View>
              ) : null}

              {history.length ? (
                <View style={{ gap: 10 }}>
                  <Text style={styles.small}>Zuletzt</Text>
                  {history.map((h) => (
                    <View key={h.at} style={styles.histRow}>
                      <Ionicons
                        name={h.ok ? 'checkmark-circle' : 'help-circle'}
                        size={18}
                        color={h.ok ? colors.accent : colors.warn}
                      />
                      <View style={{ flex: 1, gap: 2 }}>
                        <Text style={styles.histHeard} numberOfLines={1}>
                          {h.heard ? `„${h.heard}“` : '—'}
                        </Text>
                        <Text style={styles.histSay} numberOfLines={3}>
                          {h.say}
                        </Text>
                      </View>
                    </View>
                  ))}
                </View>
              ) : null}
            </>
          )}
        </View>

        {/* Assistent: Figur, Name, Anbieter */}
        {companion.assistantSettings ? (
          // neu aufbauen, wenn der Anbieter wechselt (Felder zurücksetzen)
          <AssistantSettingsCard
            key={`${companion.assistantSettings.provider}|${companion.assistantSettings.baseUrl}`}
            settings={companion.assistantSettings}
            send={companion.send}
          />
        ) : null}

        {/* Geräte */}
        <View style={[styles.card, styles.narrow]}>
          <Text style={styles.cardTitle}>Verbunden</Text>
          {others.length ? (
            others.map((d) => (
              <View key={d.addr} style={styles.histRow}>
                <Ionicons name="tablet-landscape-outline" size={20} color={colors.accent} />
                <Text style={styles.histHeard}>{d.name}</Text>
                <Text style={styles.small}>{d.addr.split(':')[0]}</Text>
              </View>
            ))
          ) : (
            <Text style={styles.dim}>Noch kein iPad verbunden.</Text>
          )}
          <Pressable
            onPress={() => window.open(deckLink, '_blank')}
            style={({ pressed }) => [styles.linkBtn, pressed && pressedStyle]}
          >
            <Ionicons name="grid-outline" size={18} color={colors.text} />
            <Text style={styles.linkText}>Deck hier im Browser öffnen</Text>
          </Pressable>
        </View>
      </View>
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  page: { padding: 28, gap: 22, maxWidth: 1280, width: '100%', alignSelf: 'center' },
  center: { flex: 1, alignItems: 'center', justifyContent: 'center', gap: 10, padding: 24 },
  header: { flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center' },
  brand: { color: colors.text, fontSize: 28, fontWeight: '800', letterSpacing: -0.5 },
  pill: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
    borderWidth: 1,
    borderRadius: 999,
    paddingHorizontal: 14,
    paddingVertical: 6,
  },
  dot: { width: 8, height: 8, borderRadius: 4 },
  pillText: { color: colors.text, fontSize: 14 },
  grid: { flexDirection: 'row', flexWrap: 'wrap', gap: 18, alignItems: 'flex-start' },
  card: { backgroundColor: colors.tile, borderRadius: radius.tile, padding: 22, gap: 12 },
  narrow: { flexGrow: 1, flexBasis: 280, maxWidth: 360 },
  wide: { flexGrow: 2, flexBasis: 480 },
  cardTitle: { color: colors.text, fontSize: 18, fontWeight: '700' },
  h2: { color: colors.text, fontSize: 18, fontWeight: '600' },
  dim: { color: colors.textDim, fontSize: 14, lineHeight: 20 },
  small: { color: colors.textMute, fontSize: 12 },
  mono: { color: colors.text, fontFamily: 'monospace', fontSize: 14 },
  qrBox: { backgroundColor: '#fff', borderRadius: 14, padding: 10, alignSelf: 'center' },
  qr: { width: 220, height: 220 },
  codeRow: { flexDirection: 'row', alignItems: 'baseline', gap: 12 },
  code: { color: colors.accent, fontSize: 30, fontWeight: '800', letterSpacing: 4, fontFamily: 'monospace' },
  rowBetween: { flexDirection: 'row', justifyContent: 'space-between', alignItems: 'baseline', flexWrap: 'wrap', gap: 6 },
  voiceRow: { flexDirection: 'row', gap: 18, alignItems: 'center' },
  micBtn: {
    width: 96,
    height: 96,
    borderRadius: 48,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
    borderWidth: 2,
    borderColor: colors.line,
  },
  kbd: {
    color: colors.text,
    fontFamily: 'monospace',
    backgroundColor: colors.tileHigh,
    paddingHorizontal: 6,
    borderRadius: 6,
  },
  bar: { height: 6, borderRadius: 3, backgroundColor: colors.tileHigh, overflow: 'hidden' },
  barFill: { height: 6, backgroundColor: colors.accent },
  inputRow: { flexDirection: 'row', gap: 10 },
  input: {
    flex: 1,
    backgroundColor: colors.bg,
    color: colors.text,
    borderRadius: radius.button,
    paddingHorizontal: 14,
    paddingVertical: 12,
    fontSize: 15,
    borderWidth: 1,
    borderColor: colors.line,
  },
  goBtn: {
    width: 48,
    borderRadius: radius.button,
    backgroundColor: colors.accent,
    alignItems: 'center',
    justifyContent: 'center',
  },
  chips: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  chip: {
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingHorizontal: 12,
    paddingVertical: 6,
  },
  chipText: { color: colors.textDim, fontSize: 13 },
  askChip: { flexDirection: 'row', alignItems: 'center', gap: 6, borderColor: colors.accent + '55' },
  histRow: { flexDirection: 'row', alignItems: 'center', gap: 10 },
  histHeard: { color: colors.text, fontSize: 14, flexShrink: 1 },
  histSay: { color: colors.textDim, fontSize: 13 },
  linkBtn: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
    backgroundColor: colors.tileHigh,
    borderRadius: radius.button,
    padding: 12,
    marginTop: 6,
  },
  linkText: { color: colors.text, fontSize: 14 },
});
