import Ionicons from '@expo/vector-icons/Ionicons';
import * as Haptics from 'expo-haptics';
import { useEffect, useState } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';

import { colors, radius } from '../theme';
import { pressedStyle } from '../ui';
import { WidgetProps } from './types';

function useNow(everyMs: number, active = true) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!active) return;
    const t = setInterval(() => setNow(Date.now()), everyMs);
    return () => clearInterval(t);
  }, [everyMs, active]);
  return now;
}

/** Uhrzeit und Datum. */
export function ClockWidget({ width, height }: WidgetProps) {
  const now = new Date(useNow(1000));
  const time = now.toLocaleTimeString('de-DE', { hour: '2-digit', minute: '2-digit' });
  const date = now.toLocaleDateString('de-DE', { weekday: 'long', day: 'numeric', month: 'long' });
  const size = Math.max(22, Math.min(height * 0.42, width * 0.28, 96));
  return (
    <View style={[styles.card, styles.center]}>
      <Text style={[styles.time, { fontSize: size }]} accessibilityRole="text">
        {time}
      </Text>
      {height > 90 ? (
        <Text style={styles.date} numberOfLines={1}>
          {date}
        </Text>
      ) : null}
    </View>
  );
}

const PRESETS = [1, 5, 10, 25, 60];

const fmt = (ms: number) => {
  const total = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const mm = String(m).padStart(h ? 2 : 1, '0');
  return `${h ? `${h}:` : ''}${mm}:${String(s).padStart(2, '0')}`;
};

type TimerState = { endAt: number | null; remaining: number; total: number; done: boolean };

/** Countdown-Timer (läuft auf dem iPad), z. B. für Pausen oder Pomodoro. */
export function TimerWidget({ width, height }: WidgetProps) {
  const [t, setT] = useState<TimerState>({ endAt: null, remaining: 5 * 60_000, total: 5 * 60_000, done: false });
  const running = t.endAt !== null;
  const now = useNow(250, running);
  const left = running ? Math.max(0, t.endAt! - now) : t.remaining;

  // Ablauf erkennen
  useEffect(() => {
    if (!running || left > 0) return;
    Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success);
    const timer = setTimeout(() => setT((s) => ({ ...s, endAt: null, remaining: 0, done: true })), 0);
    return () => clearTimeout(timer);
  }, [running, left]);

  const start = () =>
    setT((s) => ({
      ...s,
      endAt: Date.now() + (s.remaining || s.total),
      remaining: s.remaining || s.total,
      done: false,
    }));
  const pause = () => setT((s) => ({ ...s, endAt: null, remaining: Math.max(0, (s.endAt ?? 0) - Date.now()) }));
  const reset = () => setT((s) => ({ ...s, endAt: null, remaining: s.total, done: false }));
  const pick = (min: number) => setT({ endAt: null, remaining: min * 60_000, total: min * 60_000, done: false });

  const size = Math.max(28, Math.min(height * 0.3, width * 0.22, 84));
  const progress = t.total ? left / t.total : 0;

  return (
    <View style={[styles.card, { gap: 10, padding: 14 }, t.done && { backgroundColor: '#3A2A1A' }]}>
      <View style={styles.progressTrack}>
        <View style={[styles.progressFill, { width: `${progress * 100}%` }]} />
      </View>
      <View style={styles.center}>
        <Text style={[styles.time, { fontSize: size }, t.done && { color: colors.warn }]}>
          {t.done ? 'Fertig!' : fmt(left)}
        </Text>
      </View>
      {height > 200 ? (
        <View style={styles.presets}>
          {PRESETS.map((m) => (
            <Pressable
              key={m}
              onPress={() => pick(m)}
              accessibilityRole="button"
              accessibilityLabel={`${m} Minuten`}
              style={[styles.preset, !running && t.total === m * 60_000 && { backgroundColor: colors.text }]}
            >
              <Text style={[styles.presetText, !running && t.total === m * 60_000 && { color: colors.bg }]}>{m}′</Text>
            </Pressable>
          ))}
        </View>
      ) : null}
      <View style={styles.controls}>
        <Pressable
          onPress={running ? pause : start}
          accessibilityRole="button"
          accessibilityLabel={running ? 'Pause' : 'Start'}
          style={({ pressed }) => [styles.control, { backgroundColor: colors.accent }, pressed && pressedStyle]}
        >
          <Ionicons name={running ? 'pause' : 'play'} size={22} color={colors.bg} />
        </Pressable>
        <Pressable
          onPress={reset}
          accessibilityRole="button"
          accessibilityLabel="Zurücksetzen"
          style={({ pressed }) => [styles.control, pressed && pressedStyle]}
        >
          <Ionicons name="refresh" size={22} color={colors.text} />
        </Pressable>
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  card: { flex: 1, backgroundColor: colors.tile, borderRadius: radius.tile, overflow: 'hidden' },
  center: { flex: 1, alignItems: 'center', justifyContent: 'center', gap: 4 },
  time: { color: colors.text, fontWeight: '800', fontVariant: ['tabular-nums'], letterSpacing: -1 },
  date: { color: colors.textDim, fontSize: 14 },
  progressTrack: { height: 6, borderRadius: 3, backgroundColor: colors.tileHigh, overflow: 'hidden' },
  progressFill: { height: '100%', backgroundColor: colors.accent },
  presets: { flexDirection: 'row', gap: 6, justifyContent: 'center' },
  preset: {
    minWidth: 44,
    height: 40,
    paddingHorizontal: 8,
    borderRadius: 10,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
  },
  presetText: { color: colors.text, fontSize: 14, fontWeight: '600' },
  controls: { flexDirection: 'row', gap: 10 },
  control: {
    flex: 1,
    height: 48,
    borderRadius: radius.button,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
  },
});
