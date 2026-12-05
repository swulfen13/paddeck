import * as Haptics from 'expo-haptics';
import { useEffect, useRef, useState } from 'react';
import { PanResponder, Pressable, StyleSheet, Text, View } from 'react-native';

import { colors } from './theme';

type Props = {
  label: string;
  value: number; // 0..1 vom PC
  muted: boolean;
  peak: number; // 0..1 Live-Pegel
  onChange: (value: number) => void;
  onToggleMute: () => void;
};

const SEND_EVERY_MS = 40; // max. ~25 Befehle pro Sekunde beim Ziehen
const HOLD_LOCAL_MS = 700; // nach dem Loslassen kurz den eigenen Wert zeigen, bis der PC nachzieht

const clamp = (v: number) => Math.min(1, Math.max(0, v));

/** Werte, die der Gesten-Handler laufend braucht, ohne neu erzeugt zu werden. */
type Live = {
  trackHeight: number;
  server: number;
  local: number | null;
  start: number;
  lastSent: number;
  timer: ReturnType<typeof setTimeout> | undefined;
  onChange: (value: number) => void;
};

function createResponder(live: { current: Live }, setLocal: (v: number | null) => void) {
  const finish = () => {
    const l = live.current;
    if (l.local !== null) l.onChange(l.local);
    l.timer = setTimeout(() => {
      live.current.local = null;
      setLocal(null);
    }, HOLD_LOCAL_MS);
  };
  return PanResponder.create({
    onStartShouldSetPanResponder: () => true,
    onMoveShouldSetPanResponder: () => true,
    onPanResponderTerminationRequest: () => false,
    onPanResponderGrant: () => {
      const l = live.current;
      clearTimeout(l.timer);
      l.start = l.local ?? l.server;
      Haptics.selectionAsync();
    },
    onPanResponderMove: (_, g) => {
      const l = live.current;
      const v = clamp(l.start - g.dy / l.trackHeight);
      l.local = v;
      setLocal(v);
      const now = Date.now();
      if (now - l.lastSent >= SEND_EVERY_MS) {
        l.lastSent = now;
        l.onChange(v);
      }
    },
    onPanResponderRelease: finish,
    onPanResponderTerminate: finish,
  });
}

/** Senkrechter Fader: Ziehen wie an einem Mischpult (relativ, kein Springen beim Antippen). */
export function Fader({ label, value, muted, peak, onChange, onToggleMute }: Props) {
  const [local, setLocal] = useState<number | null>(null);
  const live = useRef<Live>({
    trackHeight: 1,
    server: value,
    local: null,
    start: 0,
    lastSent: 0,
    timer: undefined,
    onChange,
  });
  useEffect(() => {
    live.current.server = value;
    live.current.onChange = onChange;
  });
  useEffect(() => () => clearTimeout(live.current.timer), []);
  // Der Handler liest die Ref erst bei Gesten, nicht beim Rendern (übliches PanResponder-Muster).
  // eslint-disable-next-line react-hooks/refs
  const [responder] = useState(() => createResponder(live, setLocal));

  const shown = local ?? value;
  const pct = Math.round(shown * 100);
  const fillColor = muted ? colors.line : colors.accent;

  return (
    <View style={styles.root}>
      <Text style={styles.pct}>{muted ? 'stumm' : `${pct}%`}</Text>
      <View style={styles.trackRow}>
        <View
          style={styles.track}
          onLayout={(e) => {
            live.current.trackHeight = Math.max(1, e.nativeEvent.layout.height);
          }}
          accessible
          accessibilityRole="adjustable"
          accessibilityLabel={`${label} Lautstärke`}
          accessibilityValue={{ min: 0, max: 100, now: pct }}
          {...responder.panHandlers}
        >
          <View style={[styles.fill, { height: `${shown * 100}%`, backgroundColor: fillColor }]} />
          <View style={[styles.knob, { bottom: `${shown * 100}%` }]} />
        </View>
        <View style={styles.meter}>
          <View
            style={[
              styles.meterFill,
              {
                height: `${(muted ? 0 : peak) * 100}%`,
                backgroundColor: peak > 0.85 ? colors.warn : colors.text,
              },
            ]}
          />
        </View>
      </View>
      <Pressable
        onPress={() => {
          Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Light);
          onToggleMute();
        }}
        accessibilityRole="button"
        accessibilityLabel={`${label} ${muted ? 'Ton an' : 'stumm schalten'}`}
        style={({ pressed }) => [
          styles.mute,
          muted && { backgroundColor: colors.warn },
          pressed && { transform: [{ scale: 0.94 }] },
        ]}
      >
        <Text style={[styles.muteText, muted && { color: colors.bg }]}>M</Text>
      </Pressable>
      <Text style={styles.label} numberOfLines={1}>
        {label}
      </Text>
    </View>
  );
}

const styles = StyleSheet.create({
  root: { width: 84, alignItems: 'center', gap: 10 },
  pct: { color: colors.text, fontSize: 15, fontWeight: '600' },
  trackRow: { flex: 1, flexDirection: 'row', gap: 6 },
  track: {
    width: 56,
    borderRadius: 16,
    backgroundColor: colors.tileHigh,
    overflow: 'hidden',
    justifyContent: 'flex-end',
  },
  fill: { position: 'absolute', left: 0, right: 0, bottom: 0, opacity: 0.9 },
  knob: {
    position: 'absolute',
    left: 8,
    right: 8,
    height: 6,
    marginBottom: -3,
    borderRadius: 3,
    backgroundColor: colors.bg,
  },
  meter: {
    width: 6,
    borderRadius: 3,
    backgroundColor: colors.tileHigh,
    overflow: 'hidden',
    justifyContent: 'flex-end',
  },
  meterFill: { width: '100%' },
  mute: {
    width: 44,
    height: 44,
    borderRadius: 12,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
  },
  muteText: { color: colors.text, fontSize: 14, fontWeight: '700' },
  label: { color: colors.textDim, fontSize: 12, maxWidth: 84 },
});
