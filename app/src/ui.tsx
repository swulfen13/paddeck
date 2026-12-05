import Ionicons from '@expo/vector-icons/Ionicons';
import { ReactNode } from 'react';
import { Pressable, StyleSheet, Text, View, ViewStyle } from 'react-native';

import { colors, radius } from './theme';

export type IconName = keyof typeof Ionicons.glyphMap;

/** Rahmen aller Widgets: dunkle Karte mit optionalem Titel. */
export function Card({
  title,
  hint,
  right,
  children,
  style,
  padded = true,
}: {
  title?: string;
  hint?: string;
  right?: ReactNode;
  children: ReactNode;
  style?: ViewStyle;
  padded?: boolean;
}) {
  return (
    <View style={[styles.card, padded && styles.padded, style]}>
      {title || right ? (
        <View style={styles.head}>
          {title ? (
            <Text style={styles.title} numberOfLines={1}>
              {title}
            </Text>
          ) : (
            <View />
          )}
          {right ??
            (hint ? (
              <Text style={styles.hint} numberOfLines={1}>
                {hint}
              </Text>
            ) : null)}
        </View>
      ) : null}
      {children}
    </View>
  );
}

/** Große Taste mit Icon, Text und Unterzeile. */
export function Tile({
  icon,
  label,
  sub,
  active,
  disabled,
  onPress,
  compact,
}: {
  icon: IconName;
  label: string;
  sub?: string;
  active?: boolean;
  disabled?: boolean;
  compact?: boolean;
  onPress: () => void;
}) {
  const fg = active ? colors.bg : colors.text;
  return (
    <Pressable
      onPress={onPress}
      disabled={disabled}
      accessibilityRole="button"
      accessibilityLabel={label}
      accessibilityState={{ selected: !!active, disabled: !!disabled }}
      style={({ pressed }) => [
        styles.tile,
        active && { backgroundColor: colors.warn },
        disabled && { opacity: 0.4 },
        pressed && pressedStyle,
      ]}
    >
      <Ionicons name={icon} size={compact ? 24 : 30} color={active ? colors.bg : colors.accent} />
      <Text style={[styles.tileLabel, { color: fg }]} numberOfLines={compact ? 1 : 2}>
        {label}
      </Text>
      {sub && !compact ? (
        <Text style={[styles.tileSub, active && { color: colors.bg }]} numberOfLines={1}>
          {sub}
        </Text>
      ) : null}
    </Pressable>
  );
}

export function EmptyNote({ children }: { children: ReactNode }) {
  return <Text style={styles.empty}>{children}</Text>;
}

/** Feste, dezente Farbe pro Name, damit man Apps wiedererkennt. */
export function badgeColor(id: string) {
  const palette = ['#2F3A4A', '#3A2F4A', '#2F4A3D', '#4A3A2F', '#2F454A', '#4A2F3A'];
  let h = 0;
  for (const c of id) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return palette[h % palette.length];
}

export const initial = (name: string) => (name.match(/[A-Za-z0-9ÄÖÜäöü]/)?.[0] ?? '?').toUpperCase();

export const pressedStyle = { transform: [{ scale: 0.97 }] };

const styles = StyleSheet.create({
  card: { flex: 1, backgroundColor: colors.tile, borderRadius: radius.tile, gap: 12, overflow: 'hidden' },
  padded: { padding: 16 },
  head: { flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center', gap: 8 },
  title: { color: colors.text, fontSize: 16, fontWeight: '600', flexShrink: 1 },
  hint: { color: colors.textMute, fontSize: 12, flexShrink: 1 },
  tile: {
    flex: 1,
    backgroundColor: colors.tile,
    borderRadius: radius.tile,
    alignItems: 'center',
    justifyContent: 'center',
    gap: 6,
    padding: 6,
  },
  tileLabel: { fontSize: 14, fontWeight: '600', textAlign: 'center' },
  tileSub: { color: colors.textMute, fontSize: 11 },
  empty: { color: colors.textMute, fontSize: 13, alignSelf: 'center', textAlign: 'center' },
});
