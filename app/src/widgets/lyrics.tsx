import Ionicons from '@expo/vector-icons/Ionicons';
import { memo, useEffect, useMemo, useRef, useState } from 'react';
import {
  ActivityIndicator,
  Image,
  Pressable,
  ScrollView,
  ScrollViewInstance,
  StyleSheet,
  Text,
  View,
} from 'react-native';

import { useDeck } from '../DeckContext';
import { LyricLine, Lyrics, currentLine, fetchLyrics, wordTimings } from '../lyrics';
import { colors } from '../theme';
import { WidgetProps } from './types';
import { useCoverUri } from './media';

const TICK_MS = 80;
const DIM = 'rgba(255,255,255,0.32)';
const PAST = 'rgba(255,255,255,0.55)';

/** Karaoke-Lyrics wie bei Spicetify: aktuelle Zeile leuchtet Wort für Wort auf. */
export function LyricsWidget({ width, height }: WidgetProps) {
  const { media, mediaReceivedAt } = useDeck();
  const coverUri = useCoverUri();
  const [lyrics, setLyrics] = useState<Lyrics | null>(null);
  const [loadedKey, setLoadedKey] = useState('');
  const [error, setError] = useState(false);
  // Sync-Korrektur gilt nur für den Song, bei dem sie eingestellt wurde
  const [sync, setSync] = useState({ key: '', ms: 0 });
  const [now, setNow] = useState(() => Date.now());

  const songKey = media ? `${media.title}|${media.artist}` : '';
  const offset = sync.key === songKey ? sync.ms : 0;
  const setOffset = (f: (o: number) => number) => setSync({ key: songKey, ms: f(offset) });

  // Lyrics laden, sobald ein neuer Song läuft
  useEffect(() => {
    if (!media || !media.title) return;
    let cancelled = false;
    fetchLyrics(media)
      .then((l) => {
        if (cancelled) return;
        setLyrics(l);
        setError(false);
        setLoadedKey(`${media.title}|${media.artist}`);
      })
      .catch(() => {
        if (cancelled) return;
        setError(true);
        setLoadedKey(`${media.title}|${media.artist}`);
      });
    return () => {
      cancelled = true;
    };
    // nur bei Songwechsel neu laden, nicht bei jeder Positions-Nachricht
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [songKey]);

  // Uhr für die flüssige Position zwischen den Nachrichten vom PC
  const playing = !!media?.playing;
  useEffect(() => {
    if (!playing) return;
    const t = setInterval(() => setNow(Date.now()), TICK_MS);
    return () => clearInterval(t);
  }, [playing]);

  const position = media ? media.positionMs + (playing ? Math.max(0, now - mediaReceivedAt) : 0) + offset : 0;
  const ready = loadedKey === songKey;
  const lines = ready && lyrics?.kind === 'synced' ? lyrics.lines : null;
  const index = lines ? currentLine(lines, position) : -1;

  // Aktuelle Zeile im oberen Drittel halten
  const scroll = useRef<ScrollViewInstance>(null);
  const lineY = useRef<Record<number, number>>({});
  useEffect(() => {
    if (index < 0) {
      scroll.current?.scrollTo({ y: 0, animated: true });
      return;
    }
    const y = lineY.current[index];
    if (y !== undefined) scroll.current?.scrollTo({ y: Math.max(0, y - height * 0.3), animated: true });
  }, [index, height]);

  // Neuer Song: gemerkte Zeilenpositionen verwerfen
  useEffect(() => {
    lineY.current = {};
  }, [songKey]);

  const fontSize = Math.round(Math.max(20, Math.min(34, width / 22)));

  return (
    <View style={styles.root}>
      {coverUri ? (
        <>
          <Image source={{ uri: coverUri }} style={StyleSheet.absoluteFill} blurRadius={45} resizeMode="cover" />
          <View style={[StyleSheet.absoluteFill, { backgroundColor: 'rgba(10,11,14,0.55)' }]} />
        </>
      ) : null}

      <View style={styles.head}>
        <View style={{ flex: 1 }}>
          <Text style={styles.title} numberOfLines={1}>
            {media?.title || 'Lyrics'}
          </Text>
          <Text style={styles.artist} numberOfLines={1}>
            {media?.artist || 'Spiel einen Song ab'}
            {lines && lyrics?.kind === 'synced' && lyrics.wordSync ? ' · Wort-Timing' : ''}
          </Text>
        </View>
        {lines ? (
          <View style={styles.sync}>
            <SyncButton icon="remove" label="Lyrics früher" onPress={() => setOffset((o) => o - 250)} />
            <Pressable
              onPress={() => setOffset(() => 0)}
              accessibilityRole="button"
              accessibilityLabel="Sync zurücksetzen"
            >
              <Text style={styles.syncText}>
                {offset === 0 ? 'Sync' : `${offset > 0 ? '+' : ''}${(offset / 1000).toFixed(2)} s`}
              </Text>
            </Pressable>
            <SyncButton icon="add" label="Lyrics später" onPress={() => setOffset((o) => o + 250)} />
          </View>
        ) : null}
      </View>

      {!media ? (
        <Center icon="musical-notes-outline" text="Gerade läuft nichts." />
      ) : !ready ? (
        <View style={styles.center}>
          <ActivityIndicator color={colors.accent} />
        </View>
      ) : error ? (
        <Center icon="cloud-offline-outline" text="Lyrics konnten nicht geladen werden (Internet am iPad?)." />
      ) : lyrics?.kind === 'instrumental' ? (
        <Center icon="musical-note-outline" text="Instrumental – einfach genießen." />
      ) : lyrics?.kind === 'plain' ? (
        <ScrollView contentContainerStyle={styles.plainWrap}>
          <Text style={[styles.plain, { fontSize: fontSize * 0.8 }]}>{lyrics.text}</Text>
          <Text style={styles.note}>Für diesen Song gibt es nur Text ohne Timing.</Text>
        </ScrollView>
      ) : lines ? (
        <ScrollView
          ref={scroll}
          contentContainerStyle={[styles.lines, { paddingBottom: height * 0.6 }]}
          showsVerticalScrollIndicator={false}
        >
          {lines.map((line, i) => (
            <View
              key={i}
              onLayout={(e) => {
                lineY.current[i] = e.nativeEvent.layout.y;
              }}
            >
              {i === index ? (
                <ActiveLine line={line} position={position} fontSize={fontSize} />
              ) : (
                <StaticLine text={line.text} past={i < index} fontSize={fontSize} />
              )}
            </View>
          ))}
          <Text style={styles.credit}>Lyrics: LRCLIB</Text>
        </ScrollView>
      ) : (
        <Center icon="search-outline" text="Keine Lyrics für diesen Song gefunden." />
      )}
    </View>
  );
}

/** Zeile, die gerade gesungen wird: Wörter leuchten nacheinander auf. */
function ActiveLine({ line, position, fontSize }: { line: LyricLine; position: number; fontSize: number }) {
  const words = useMemo(() => wordTimings(line), [line]);
  if (!line.text) return <Dots fontSize={fontSize} active />;
  return (
    <Text style={[styles.line, { fontSize, lineHeight: fontSize * 1.3 }]}>
      {words.map((w, i) => {
        const lit = w.start <= position;
        return (
          <Text key={i} style={lit ? styles.lit : { color: DIM }}>
            {w.text}
            {line.words && i < words.length - 1 && !/\s$/.test(w.text) ? ' ' : ''}
          </Text>
        );
      })}
    </Text>
  );
}

const StaticLine = memo(function StaticLine({
  text,
  past,
  fontSize,
}: {
  text: string;
  past: boolean;
  fontSize: number;
}) {
  if (!text) return <Dots fontSize={fontSize} />;
  return <Text style={[styles.line, { fontSize, lineHeight: fontSize * 1.3, color: past ? PAST : DIM }]}>{text}</Text>;
});

function Dots({ fontSize, active }: { fontSize: number; active?: boolean }) {
  return <Text style={[styles.line, { fontSize, color: active ? colors.text : DIM }]}>• • •</Text>;
}

function Center({ icon, text }: { icon: keyof typeof Ionicons.glyphMap; text: string }) {
  return (
    <View style={styles.center}>
      <Ionicons name={icon} size={36} color={colors.textMute} />
      <Text style={styles.centerText}>{text}</Text>
    </View>
  );
}

function SyncButton({ icon, label, onPress }: { icon: 'add' | 'remove'; label: string; onPress: () => void }) {
  return (
    <Pressable onPress={onPress} accessibilityRole="button" accessibilityLabel={label} style={styles.syncButton}>
      <Ionicons name={icon} size={18} color={colors.text} />
    </Pressable>
  );
}

const styles = StyleSheet.create({
  root: { flex: 1, borderRadius: 22, overflow: 'hidden', backgroundColor: '#15171B' },
  head: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
    paddingHorizontal: 20,
    paddingTop: 16,
    paddingBottom: 8,
  },
  title: { color: colors.text, fontSize: 16, fontWeight: '700' },
  artist: { color: 'rgba(255,255,255,0.6)', fontSize: 13 },
  sync: { flexDirection: 'row', alignItems: 'center', gap: 6 },
  syncButton: {
    width: 44,
    height: 44,
    borderRadius: 12,
    backgroundColor: 'rgba(255,255,255,0.12)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  syncText: { color: 'rgba(255,255,255,0.75)', fontSize: 12, minWidth: 54, textAlign: 'center' },
  lines: { paddingHorizontal: 24, paddingTop: 12, gap: 14 },
  line: { fontWeight: '800', letterSpacing: -0.3 },
  lit: {
    color: '#FFFFFF',
    textShadowColor: 'rgba(255,255,255,0.55)',
    textShadowRadius: 14,
    textShadowOffset: { width: 0, height: 0 },
  },
  credit: { color: 'rgba(255,255,255,0.35)', fontSize: 11, marginTop: 24 },
  plainWrap: { paddingHorizontal: 24, paddingBottom: 24, gap: 16 },
  plain: { color: 'rgba(255,255,255,0.85)', fontWeight: '700', lineHeight: 34 },
  note: { color: 'rgba(255,255,255,0.45)', fontSize: 12 },
  center: { flex: 1, alignItems: 'center', justifyContent: 'center', gap: 10, padding: 24 },
  centerText: { color: 'rgba(255,255,255,0.7)', fontSize: 14, textAlign: 'center' },
});
