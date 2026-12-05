import Ionicons from '@expo/vector-icons/Ionicons';
import * as Haptics from 'expo-haptics';
import { useEffect, useRef, useState } from 'react';
import { PanResponder, Pressable, StyleSheet, Text, View } from 'react-native';

import { useDeck } from '../DeckContext';
import { Channel } from '../protocol';
import { colors, radius } from '../theme';
import { IconName, Tile, badgeColor, initial, pressedStyle } from '../ui';
import { WidgetProps } from './types';

const clamp = (v: number) => Math.min(1, Math.max(0, v));

/** Kanal (App oder Gesamt) für ein Ziel aus der Widget-Einstellung. */
function useChannel(target: string | undefined): { id: string; name: string; channel: Channel | null } {
  const { audio } = useDeck();
  const id = target ?? 'master';
  if (id === 'master') return { id, name: 'Gesamt', channel: audio?.master ?? null };
  const app = audio?.apps.find((a) => a.id === id);
  return { id, name: app?.name ?? id.charAt(0).toUpperCase() + id.slice(1), channel: app ?? null };
}

type SliderLive = {
  value: number;
  local: number | null;
  start: number;
  width: number;
  lastSent: number;
  onChange: (v: number) => void;
};

function createSlider(live: { current: SliderLive }, setLocal: (v: number | null) => void) {
  return PanResponder.create({
    onStartShouldSetPanResponder: () => true,
    onMoveShouldSetPanResponder: () => true,
    onPanResponderTerminationRequest: () => false,
    onPanResponderGrant: () => {
      const l = live.current;
      l.start = l.local ?? l.value;
      Haptics.selectionAsync();
    },
    onPanResponderMove: (_, g) => {
      const l = live.current;
      const v = clamp(l.start + g.dx / l.width);
      l.local = v;
      setLocal(v);
      const now = Date.now();
      if (now - l.lastSent >= 40) {
        l.lastSent = now;
        l.onChange(v);
      }
    },
    onPanResponderRelease: () => {
      const l = live.current;
      if (l.local !== null) l.onChange(l.local);
      setTimeout(() => {
        live.current.local = null;
        setLocal(null);
      }, 700);
    },
  });
}

/** Waagerechter Einzel-Regler für eine App. */
export function AppSliderWidget({ widget, height }: WidgetProps) {
  const { send } = useDeck();
  const { id, name, channel } = useChannel(widget.config?.target);
  const [local, setLocal] = useState<number | null>(null);
  const live = useRef<SliderLive>({
    value: channel?.volume ?? 0,
    local: null,
    start: 0,
    width: 1,
    lastSent: 0,
    onChange: () => {},
  });
  useEffect(() => {
    live.current.value = channel?.volume ?? 0;
    live.current.onChange = (value) => send({ action: 'audio.setVolume', target: id, value });
  });
  // Der Handler liest die Ref erst bei Gesten (übliches PanResponder-Muster).
  // eslint-disable-next-line react-hooks/refs
  const [responder] = useState(() => createSlider(live, setLocal));

  const value = local ?? channel?.volume ?? 0;
  const muted = channel?.muted ?? false;
  const peak = muted ? 0 : (channel?.peak ?? 0);

  return (
    <View style={[styles.card, { paddingVertical: height > 120 ? 14 : 8 }]}>
      <View style={styles.sliderHead}>
        <Text style={styles.name} numberOfLines={1}>
          {name}
        </Text>
        <Text style={styles.value}>{channel ? (muted ? 'stumm' : `${Math.round(value * 100)}%`) : 'still'}</Text>
        <Pressable
          onPress={() => channel && send({ action: 'audio.toggleMute', target: id })}
          accessibilityRole="button"
          accessibilityLabel={`${name} ${muted ? 'Ton an' : 'stumm schalten'}`}
          style={[styles.muteSmall, muted && { backgroundColor: colors.warn }]}
        >
          <Ionicons name={muted ? 'volume-mute' : 'volume-high'} size={18} color={muted ? colors.bg : colors.text} />
        </Pressable>
      </View>
      <View
        style={styles.track}
        onLayout={(e) => {
          live.current.width = Math.max(1, e.nativeEvent.layout.width);
        }}
        accessible
        accessibilityRole="adjustable"
        accessibilityLabel={`${name} Lautstärke`}
        accessibilityValue={{ min: 0, max: 100, now: Math.round(value * 100) }}
        {...responder.panHandlers}
      >
        <View
          style={[styles.fill, { width: `${value * 100}%`, backgroundColor: muted ? colors.line : colors.accent }]}
        />
        <View style={[styles.peak, { width: `${peak * 100}%` }]} />
      </View>
    </View>
  );
}

/** Eine App mit einem Tipp stumm schalten. */
export function AppMuteWidget({ widget, height, width }: WidgetProps) {
  const { send } = useDeck();
  const { id, name, channel } = useChannel(widget.config?.target);
  const muted = channel?.muted ?? false;
  return (
    <Tile
      icon={muted ? 'volume-mute' : 'volume-high-outline'}
      label={name}
      sub={channel ? (muted ? 'stumm' : `${Math.round(channel.volume * 100)}%`) : 'gerade still'}
      active={muted}
      disabled={!channel}
      compact={height < 110 || width < 100}
      onPress={() => send({ action: 'audio.toggleMute', target: id })}
    />
  );
}

/** Lauter / leiser in 5-%-Schritten für eine App oder alles. */
export function VolumeStepWidget({ widget, width, height }: WidgetProps) {
  const { send } = useDeck();
  const { id, name, channel } = useChannel(widget.config?.target);
  const vertical = height >= width;
  const step = (d: number) => {
    if (!channel) return;
    Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Light);
    send({ action: 'audio.setVolume', target: id, value: clamp(Math.round((channel.volume + d) * 20) / 20) });
  };
  return (
    <View style={[styles.card, styles.stepCard, { flexDirection: vertical ? 'column' : 'row' }]}>
      <StepButton icon="add" label={`${name} lauter`} onPress={() => step(0.05)} disabled={!channel} />
      <View style={styles.stepMiddle}>
        <Text style={styles.stepValue}>{channel ? `${Math.round(channel.volume * 100)}%` : '–'}</Text>
        <Text style={styles.stepName} numberOfLines={1}>
          {name}
        </Text>
      </View>
      <StepButton icon="remove" label={`${name} leiser`} onPress={() => step(-0.05)} disabled={!channel} />
    </View>
  );
}

function StepButton({
  icon,
  label,
  onPress,
  disabled,
}: {
  icon: IconName;
  label: string;
  onPress: () => void;
  disabled?: boolean;
}) {
  return (
    <Pressable
      onPress={onPress}
      disabled={disabled}
      accessibilityRole="button"
      accessibilityLabel={label}
      style={({ pressed }) => [styles.stepButton, disabled && { opacity: 0.4 }, pressed && pressedStyle]}
    >
      <Ionicons name={icon} size={26} color={colors.accent} />
    </Pressable>
  );
}

/** Ein bestimmtes Programm starten (läuft es schon, holt Windows es meist nach vorne). */
export function AppButtonWidget({ widget, width, height }: WidgetProps) {
  const { press, launcher } = useDeck();
  const c = widget.config ?? {};
  const item = launcher.find((i) => i.id === c.target);
  const name = item?.name ?? c.label ?? 'Programm';
  const size = Math.min(width, height) < 120 ? 36 : 52;
  return (
    <Pressable
      onPress={() => (c.target ? press({ action: 'app.launch', target: c.target }) : undefined)}
      accessibilityRole="button"
      accessibilityLabel={c.target ? `${name} starten` : 'Programm wählen'}
      style={({ pressed }) => [styles.card, styles.center, pressed && pressedStyle]}
    >
      {c.target ? (
        <>
          <View style={[styles.badge, { width: size, height: size, backgroundColor: badgeColor(name) }]}>
            <Text style={[styles.badgeText, { fontSize: size * 0.42 }]}>{initial(name)}</Text>
          </View>
          <Text style={styles.name} numberOfLines={2}>
            {name}
          </Text>
        </>
      ) : (
        <Text style={styles.hint}>Zahnrad → Programm wählen</Text>
      )}
    </Pressable>
  );
}

/** Ein einzelner Sound aus Potato Clips. */
export function SoundTileWidget({ widget, height, width }: WidgetProps) {
  const { soundboard, press } = useDeck();
  const c = widget.config ?? {};
  const sound = soundboard?.sounds.find((s) => s.id === c.target);
  const name = sound?.name ?? c.label ?? 'Sound';
  const color = sound && /^#[0-9a-f]{3,8}$/i.test(sound.color) ? sound.color : colors.line;
  if (!c.target) {
    return (
      <View style={[styles.card, styles.center]}>
        <Text style={styles.hint}>Zahnrad → Sound wählen</Text>
      </View>
    );
  }
  return (
    <Pressable
      onPress={() => press({ action: 'soundboard.play', target: c.target! })}
      disabled={!soundboard?.available}
      accessibilityRole="button"
      accessibilityLabel={`${name} abspielen`}
      style={({ pressed }) => [
        styles.card,
        styles.center,
        { borderWidth: 2, borderColor: sound?.playing ? colors.accent : 'transparent' },
        !soundboard?.available && { opacity: 0.4 },
        pressed && pressedStyle,
      ]}
    >
      <View style={[styles.stripe, { backgroundColor: color }]} />
      <Ionicons
        name={sound?.playing ? 'volume-high' : 'play'}
        size={Math.min(width, height) < 120 ? 20 : 28}
        color={colors.accent}
      />
      <Text style={styles.name} numberOfLines={2}>
        {name}
      </Text>
    </Pressable>
  );
}

/** Mit einem Tipp zwischen zwei Ausgabegeräten wechseln (z. B. Kopfhörer ↔ Lautsprecher). */
export function OutputToggleWidget({ widget, height, width }: WidgetProps) {
  const { audio, press } = useDeck();
  const c = widget.config ?? {};
  const a = audio?.outputs.find((o) => o.id === c.target);
  const b = audio?.outputs.find((o) => o.id === c.targetB);
  if (!c.target || !c.targetB) {
    return (
      <View style={[styles.card, styles.center]}>
        <Text style={styles.hint}>Zahnrad → zwei Geräte wählen</Text>
      </View>
    );
  }
  const onA = a?.default ?? false;
  const current = onA ? (a?.name ?? c.label) : (b?.name ?? c.labelB);
  const next = onA ? c.targetB : c.target;
  return (
    <Tile
      icon={onA ? 'headset-outline' : 'volume-high-outline'}
      label={shortName(current ?? 'Gerät')}
      sub="tippen = wechseln"
      compact={height < 110 || width < 100}
      onPress={() => press({ action: 'audio.setOutput', target: next })}
    />
  );
}

/** "Kopfhörer (OW810)" -> "OW810" – kurze Gerätenamen für kleine Tasten. */
export const shortName = (name: string) => name.match(/\(([^)]+)\)/)?.[1] ?? name;

/** CPU und RAM klein. */
export function CpuMiniWidget({ width }: WidgetProps) {
  const { stats } = useDeck();
  const mem = stats && stats.memTotal ? Math.round((stats.memUsed / stats.memTotal) * 100) : null;
  const row = width > 200;
  return (
    <View style={[styles.card, styles.center, row && { flexDirection: 'row', gap: 20 }]}>
      <Mini label="CPU" value={stats ? Math.round(stats.cpu) : null} />
      <Mini label="RAM" value={mem} />
    </View>
  );
}

function Mini({ label, value }: { label: string; value: number | null }) {
  return (
    <View style={{ alignItems: 'center' }}>
      <Text style={[styles.miniValue, value !== null && value > 85 && { color: colors.warn }]}>
        {value === null ? '–' : `${value}%`}
      </Text>
      <Text style={styles.miniLabel}>{label}</Text>
    </View>
  );
}

const styles = StyleSheet.create({
  card: { flex: 1, backgroundColor: colors.tile, borderRadius: radius.tile, paddingHorizontal: 14, overflow: 'hidden' },
  center: { alignItems: 'center', justifyContent: 'center', gap: 8, paddingVertical: 8 },
  sliderHead: { flexDirection: 'row', alignItems: 'center', gap: 10, marginBottom: 8 },
  name: { flexShrink: 1, color: colors.text, fontSize: 14, fontWeight: '700', textAlign: 'center' },
  value: { flex: 1, color: colors.textDim, fontSize: 13, textAlign: 'right', fontVariant: ['tabular-nums'] },
  muteSmall: {
    width: 40,
    height: 40,
    borderRadius: 12,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
  },
  track: {
    flex: 1,
    minHeight: 36,
    maxHeight: 64,
    borderRadius: 14,
    backgroundColor: colors.tileHigh,
    overflow: 'hidden',
    justifyContent: 'center',
  },
  fill: { position: 'absolute', left: 0, top: 0, bottom: 0, opacity: 0.9 },
  peak: { position: 'absolute', left: 0, bottom: 0, height: 4, backgroundColor: colors.text, opacity: 0.8 },
  stepCard: { alignItems: 'stretch', justifyContent: 'space-between', gap: 8, paddingVertical: 10 },
  stepButton: {
    flex: 1,
    minHeight: 44,
    minWidth: 44,
    borderRadius: radius.button,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
  },
  stepMiddle: { alignItems: 'center', justifyContent: 'center', paddingHorizontal: 4 },
  stepValue: { color: colors.text, fontSize: 18, fontWeight: '700' },
  stepName: { color: colors.textMute, fontSize: 11 },
  badge: { borderRadius: 14, alignItems: 'center', justifyContent: 'center' },
  badgeText: { color: colors.text, fontWeight: '800' },
  hint: { color: colors.textMute, fontSize: 12, textAlign: 'center' },
  stripe: { position: 'absolute', left: 0, top: 0, bottom: 0, width: 5 },
  miniValue: { color: colors.text, fontSize: 26, fontWeight: '800' },
  miniLabel: { color: colors.textMute, fontSize: 12 },
});
