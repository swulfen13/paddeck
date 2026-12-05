import Ionicons from '@expo/vector-icons/Ionicons';
import { useMemo, useState } from 'react';
import { FlatList, Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';

import { useDeck } from '../DeckContext';
import { colors, radius } from '../theme';
import { Card, EmptyNote, IconName, pressedStyle } from '../ui';
import { WidgetProps } from './types';

const ALL = '__alle__';

/** Farbe aus Potato Clips übernehmen, nur gültige Hex-Werte. */
const safeColor = (c: string) => (/^#[0-9a-f]{3,8}$/i.test(c) ? c : colors.line);

/** Sounds aus Potato Clips – landen wie gewohnt auch in Discord. */
export function SoundboardWidget({ width, height }: WidgetProps) {
  const { soundboard, launcher, press } = useDeck();
  const [folder, setFolder] = useState(ALL);
  const online = soundboard?.available ?? false;
  const columns = Math.max(1, Math.floor((width - 32 + 10) / 150));
  const showActions = height > 220;

  const folders = useMemo(() => {
    const set = new Set((soundboard?.sounds ?? []).map((s) => s.folder).filter(Boolean));
    return [...set].sort((a, b) => a.localeCompare(b));
  }, [soundboard]);

  const sounds = useMemo(() => {
    const list = (soundboard?.sounds ?? []).filter((s) => folder === ALL || s.folder === folder);
    return [...list].sort((a, b) => Number(b.fav) - Number(a.fav) || a.name.localeCompare(b.name));
  }, [soundboard, folder]);

  const potatoApp = launcher.find((i) => /potato/i.test(i.name));

  return (
    <Card title="Soundboard" hint="über Potato Clips">
      {showActions ? (
        <View style={styles.actions}>
          <Action
            icon="stop"
            label="Stopp"
            warn
            disabled={!online}
            onPress={() => press({ action: 'soundboard.stop' })}
          />
          <Action
            icon="shuffle"
            label="Zufall"
            disabled={!online}
            onPress={() => press({ action: 'soundboard.random' })}
          />
          <Action
            icon="cut-outline"
            label="Clip"
            disabled={!online}
            onPress={() => press({ action: 'soundboard.clip' })}
          />
          <Action
            icon="mic-circle-outline"
            label={soundboard?.voice.enabled ? 'Stimme an' : 'Stimme aus'}
            active={soundboard?.voice.enabled}
            disabled={!online}
            onPress={() => press({ action: 'soundboard.voiceToggle' })}
          />
        </View>
      ) : null}

      {!online ? (
        <View style={styles.offline}>
          <Ionicons name="volume-mute-outline" size={36} color={colors.textMute} />
          <Text style={styles.offlineText}>{soundboard?.hint ?? 'Warte auf Potato Clips …'}</Text>
          {potatoApp ? (
            <Pressable
              onPress={() => press({ action: 'app.launch', target: potatoApp.id })}
              accessibilityRole="button"
              style={({ pressed }) => [styles.startButton, pressed && pressedStyle]}
            >
              <Text style={styles.startText}>Potato Clips starten</Text>
            </Pressable>
          ) : null}
        </View>
      ) : (
        <>
          {folders.length > 0 ? (
            <ScrollView horizontal showsHorizontalScrollIndicator={false} contentContainerStyle={styles.chips}>
              {[ALL, ...folders].map((f) => (
                <Pressable
                  key={f}
                  onPress={() => setFolder(f)}
                  accessibilityRole="button"
                  accessibilityState={{ selected: folder === f }}
                  style={[styles.chip, folder === f && styles.chipActive]}
                >
                  <Text style={[styles.chipText, folder === f && { color: colors.bg }]}>{f === ALL ? 'Alle' : f}</Text>
                </Pressable>
              ))}
            </ScrollView>
          ) : null}
          <FlatList
            key={columns}
            data={sounds}
            keyExtractor={(s) => s.id}
            numColumns={columns}
            columnWrapperStyle={columns > 1 ? { gap: 10 } : undefined}
            contentContainerStyle={{ gap: 10, paddingBottom: 8 }}
            ListEmptyComponent={<EmptyNote>Keine Sounds in Potato Clips.</EmptyNote>}
            renderItem={({ item }) => (
              <Pressable
                onPress={() => press({ action: 'soundboard.play', target: item.id })}
                accessibilityRole="button"
                accessibilityLabel={`${item.name} abspielen`}
                style={({ pressed }) => [
                  styles.sound,
                  { maxWidth: `${100 / columns}%`, borderColor: item.playing ? colors.accent : 'transparent' },
                  pressed && pressedStyle,
                ]}
              >
                <View style={[styles.soundStripe, { backgroundColor: safeColor(item.color) }]} />
                <View style={styles.soundTop}>
                  <Ionicons
                    name={item.playing ? 'volume-high' : 'play'}
                    size={18}
                    color={item.playing ? colors.accent : colors.textDim}
                  />
                  {item.fav ? <Ionicons name="star" size={14} color={colors.accent} /> : null}
                </View>
                <Text style={styles.soundName} numberOfLines={2}>
                  {item.name}
                </Text>
              </Pressable>
            )}
          />
        </>
      )}
    </Card>
  );
}

function Action({
  icon,
  label,
  active,
  warn,
  disabled,
  onPress,
}: {
  icon: IconName;
  label: string;
  active?: boolean;
  warn?: boolean;
  disabled?: boolean;
  onPress: () => void;
}) {
  return (
    <Pressable
      onPress={onPress}
      disabled={disabled}
      accessibilityRole="button"
      accessibilityLabel={label}
      style={({ pressed }) => [
        styles.action,
        active && { backgroundColor: colors.accent },
        disabled && { opacity: 0.4 },
        pressed && pressedStyle,
      ]}
    >
      <Ionicons name={icon} size={22} color={active ? colors.bg : warn ? colors.warn : colors.accent} />
      <Text style={[styles.actionText, active && { color: colors.bg }]} numberOfLines={1}>
        {label}
      </Text>
    </Pressable>
  );
}

const styles = StyleSheet.create({
  actions: { flexDirection: 'row', gap: 10 },
  action: {
    flex: 1,
    height: 60,
    borderRadius: radius.button,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
    gap: 4,
  },
  actionText: { color: colors.text, fontSize: 12, fontWeight: '600' },
  chips: { gap: 8 },
  chip: {
    height: 36,
    paddingHorizontal: 14,
    borderRadius: 18,
    backgroundColor: colors.tileHigh,
    justifyContent: 'center',
  },
  chipActive: { backgroundColor: colors.text },
  chipText: { color: colors.textDim, fontSize: 13, fontWeight: '600' },
  sound: {
    flex: 1,
    height: 92,
    borderRadius: 16,
    borderWidth: 2,
    backgroundColor: '#1F2227',
    padding: 12,
    paddingLeft: 16,
    justifyContent: 'space-between',
    overflow: 'hidden',
  },
  soundStripe: { position: 'absolute', left: 0, top: 0, bottom: 0, width: 5 },
  soundTop: { flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center' },
  soundName: { color: colors.text, fontSize: 14, fontWeight: '600' },
  offline: { flex: 1, alignItems: 'center', justifyContent: 'center', gap: 12, padding: 16 },
  offlineText: { color: colors.textDim, fontSize: 14, textAlign: 'center', maxWidth: 320 },
  startButton: {
    height: 52,
    paddingHorizontal: 24,
    borderRadius: radius.button,
    backgroundColor: colors.accent,
    justifyContent: 'center',
  },
  startText: { color: colors.bg, fontSize: 15, fontWeight: '700' },
});
