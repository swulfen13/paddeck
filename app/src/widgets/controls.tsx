import Ionicons from '@expo/vector-icons/Ionicons';
import { Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';

import { useDeck } from '../DeckContext';
import { useDialog } from '../dialog';
import { Command } from '../protocol';
import { colors, radius } from '../theme';
import { Card, EmptyNote, IconName, Tile, badgeColor, initial, pressedStyle } from '../ui';
import { WidgetProps } from './types';

/** Sonderaktionen, die eine Taste statt einer Tastenkombi auslösen kann. */
export const KEY_ACTIONS: { value: string; label: string }[] = [
  { value: '', label: 'Tastenkombi' },
  { value: 'spotify.like', label: 'Spotify: Song liken' },
  { value: 'media.playPause', label: 'Play / Pause' },
  { value: 'media.next', label: 'Nächster Song' },
  { value: 'media.previous', label: 'Vorheriger Song' },
  { value: 'mic.toggleMute', label: 'Mikro stumm' },
  { value: 'soundboard.stop', label: 'Soundboard: alle stoppen' },
  { value: 'soundboard.random', label: 'Soundboard: Zufall' },
  { value: 'soundboard.clip', label: 'Potato: Clip speichern' },
  { value: 'power.lock', label: 'PC sperren' },
  { value: 'power.monitorOff', label: 'Bildschirm aus' },
];

/** Frei belegbare Taste: Tastenkombi oder Sonderaktion. */
export function KeyWidget({ widget, height, width }: WidgetProps) {
  const { press } = useDeck();
  const dialog = useDialog();
  const c = widget.config ?? {};
  const run = () => {
    if (c.action) press({ action: c.action } as Command);
    else if (c.combo) press({ action: 'keys.send', combo: c.combo });
    else dialog.alert('Taste ist noch leer', 'Im Bearbeiten-Modus auf das Zahnrad tippen und eine Aktion wählen.');
  };
  return (
    <Tile
      icon={(c.icon as IconName) || 'keypad-outline'}
      label={c.label || 'Neue Taste'}
      sub={c.sub || c.combo}
      compact={height < 110 || width < 100}
      onPress={run}
    />
  );
}

/** Offene Programme – antippen holt sie nach vorne. */
export function FocusWidget(_: WidgetProps) {
  const { windows, press } = useDeck();
  return (
    <Card title="Fokus" hint="Tippen = in den Vordergrund">
      <ScrollView horizontal contentContainerStyle={styles.focusRow} showsHorizontalScrollIndicator={false}>
        {windows?.apps.map((app) => {
          const active = windows.focused === app.id;
          return (
            <Pressable
              key={app.id}
              onPress={() => press({ action: 'window.focus', target: app.id })}
              accessibilityRole="button"
              accessibilityLabel={`${app.name} öffnen`}
              accessibilityState={{ selected: active }}
              style={({ pressed }) => [styles.focusApp, active && styles.focusAppActive, pressed && pressedStyle]}
            >
              <View style={[styles.badge, { backgroundColor: active ? colors.accent : badgeColor(app.id) }]}>
                <Text style={[styles.badgeText, active && { color: colors.bg }]}>{initial(app.name)}</Text>
              </View>
              <Text style={styles.focusName} numberOfLines={1}>
                {app.name}
              </Text>
            </Pressable>
          );
        })}
        {!windows ? <EmptyNote>Warte auf Fenster vom PC …</EmptyNote> : null}
      </ScrollView>
    </Card>
  );
}

const DESKTOP_ACTIONS: { label: string; icon: IconName; combo: string }[] = [
  { label: 'Vorheriger', icon: 'chevron-back', combo: 'win+ctrl+left' },
  { label: 'Nächster', icon: 'chevron-forward', combo: 'win+ctrl+right' },
  { label: 'Übersicht', icon: 'grid-outline', combo: 'win+tab' },
  { label: 'Neu', icon: 'add', combo: 'win+ctrl+d' },
  { label: 'Schließen', icon: 'close', combo: 'win+ctrl+f4' },
];

/** Virtuelle Desktops von Windows. */
export function DesktopsWidget({ width }: WidgetProps) {
  const { press } = useDeck();
  const oneRow = width > 420;
  const rows = oneRow ? [DESKTOP_ACTIONS] : [DESKTOP_ACTIONS.slice(0, 3), DESKTOP_ACTIONS.slice(3)];
  return (
    <Card title="Virtuelle Desktops">
      {rows.map((row, i) => (
        <View key={i} style={styles.desktopRow}>
          {row.map((a) => (
            <Pressable
              key={a.combo}
              onPress={() => press({ action: 'keys.send', combo: a.combo })}
              accessibilityRole="button"
              accessibilityLabel={a.label}
              style={({ pressed }) => [styles.desktopButton, pressed && pressedStyle]}
            >
              <Ionicons name={a.icon} size={22} color={colors.accent} />
              <Text style={styles.desktopLabel} numberOfLines={1}>
                {a.label}
              </Text>
            </Pressable>
          ))}
        </View>
      ))}
    </Card>
  );
}

type PowerAction = { label: string; icon: IconName; cmd: Command; confirm?: string };

const POWER: PowerAction[] = [
  { label: 'Sperren', icon: 'lock-closed-outline', cmd: { action: 'power.lock' } },
  { label: 'Bildschirm aus', icon: 'moon-outline', cmd: { action: 'power.monitorOff' } },
  {
    label: 'Energiesparen',
    icon: 'bed-outline',
    cmd: { action: 'power.sleep' },
    confirm: 'Der PC geht in den Energiesparmodus. Das iPad verliert die Verbindung, bis er wieder wach ist.',
  },
  {
    label: 'Neu starten',
    icon: 'refresh-outline',
    cmd: { action: 'power.restart' },
    confirm: 'Der PC startet sofort neu. Nicht gespeicherte Arbeit geht verloren.',
  },
  {
    label: 'Herunterfahren',
    icon: 'power-outline',
    cmd: { action: 'power.shutdown' },
    confirm: 'Der PC fährt sofort herunter. Nicht gespeicherte Arbeit geht verloren.',
  },
];

/** Sperren, Bildschirm aus, Energiesparen, Neustart, Herunterfahren. */
export function PowerWidget({ width, height }: WidgetProps) {
  const { press } = useDeck();
  const dialog = useDialog();
  const run = (p: PowerAction) => {
    if (!p.confirm) return press(p.cmd);
    dialog.alert(`${p.label}?`, p.confirm, [
      { text: 'Abbrechen', style: 'cancel' },
      { text: p.label, style: 'destructive', onPress: () => press(p.cmd) },
    ]);
  };
  const horizontal = width > height;
  return (
    <Card title="PC">
      <View style={[styles.powerList, horizontal && { flexDirection: 'row' }]}>
        {POWER.map((p) => (
          <Pressable
            key={p.label}
            onPress={() => run(p)}
            accessibilityRole="button"
            accessibilityLabel={p.label}
            style={({ pressed }) => [styles.powerButton, pressed && pressedStyle]}
          >
            <Ionicons name={p.icon} size={22} color={p.confirm ? colors.warn : colors.accent} />
            <Text style={styles.powerLabel} numberOfLines={1}>
              {p.label}
            </Text>
          </Pressable>
        ))}
      </View>
    </Card>
  );
}

const styles = StyleSheet.create({
  focusRow: { gap: 10, flexGrow: 1 },
  focusApp: {
    width: 92,
    borderRadius: 14,
    backgroundColor: '#1F2227',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 6,
    paddingVertical: 8,
  },
  focusAppActive: { backgroundColor: '#2A2E36', borderWidth: 2, borderColor: colors.accent },
  badge: { width: 40, height: 40, borderRadius: 11, alignItems: 'center', justifyContent: 'center' },
  badgeText: { color: colors.text, fontSize: 17, fontWeight: '700' },
  focusName: { color: colors.textDim, fontSize: 12, maxWidth: 80 },

  desktopRow: { flex: 1, flexDirection: 'row', gap: 10 },
  desktopButton: {
    flex: 1,
    minHeight: 52,
    borderRadius: radius.button,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
    gap: 4,
    paddingHorizontal: 4,
  },
  desktopLabel: { color: colors.text, fontSize: 12, fontWeight: '600' },

  powerList: { flex: 1, gap: 10 },
  powerButton: {
    flex: 1,
    minHeight: 48,
    maxHeight: 96,
    borderRadius: radius.button,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
    gap: 4,
    paddingHorizontal: 4,
  },
  powerLabel: { color: colors.text, fontSize: 13, fontWeight: '600' },
});
