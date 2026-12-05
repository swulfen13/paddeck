import Ionicons from '@expo/vector-icons/Ionicons';
import { Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';

import { useDeck } from '../DeckContext';
import { Fader } from '../Fader';
import { OutputDevice } from '../protocol';
import { colors, radius } from '../theme';
import { Card, EmptyNote, IconName, Tile, pressedStyle } from '../ui';
import { WidgetProps } from './types';

/** Gesamtlautstärke + ein Fader pro App mit Ton. */
export function MixerWidget(_: WidgetProps) {
  const { audio, send } = useDeck();
  return (
    <Card title="Mixer" hint="Ziehen = Lautstärke · M = stumm">
      <ScrollView horizontal contentContainerStyle={styles.faders} showsHorizontalScrollIndicator={false}>
        {audio?.master ? (
          <Fader
            label="Gesamt"
            value={audio.master.volume}
            muted={audio.master.muted}
            peak={audio.master.peak}
            onChange={(value) => send({ action: 'audio.setVolume', target: 'master', value })}
            onToggleMute={() => send({ action: 'audio.toggleMute', target: 'master' })}
          />
        ) : null}
        {audio?.master && audio.apps.length > 0 ? <View style={styles.divider} /> : null}
        {audio?.apps.map((app) => (
          <Fader
            key={app.id}
            label={app.name}
            value={app.volume}
            muted={app.muted}
            peak={app.peak}
            onChange={(value) => send({ action: 'audio.setVolume', target: app.id, value })}
            onToggleMute={() => send({ action: 'audio.toggleMute', target: app.id })}
          />
        ))}
        {!audio ? <EmptyNote>Warte auf Audio vom PC …</EmptyNote> : null}
      </ScrollView>
    </Card>
  );
}

/** Ein einzelner Fader für eine feste App (z. B. nur Spotify) oder die Gesamtlautstärke. */
export function AppFaderWidget({ widget }: WidgetProps) {
  const { audio, send } = useDeck();
  const target = widget.config?.target ?? 'master';
  const channel = target === 'master' ? audio?.master : audio?.apps.find((a) => a.id === target);
  const label =
    target === 'master' ? 'Gesamt' : (audio?.apps.find((a) => a.id === target)?.name ?? widget.config?.label ?? target);
  return (
    <Card padded={false} style={styles.single}>
      {channel ? (
        <Fader
          label={label}
          value={channel.volume}
          muted={channel.muted}
          peak={channel.peak}
          onChange={(value) => send({ action: 'audio.setVolume', target, value })}
          onToggleMute={() => send({ action: 'audio.toggleMute', target })}
        />
      ) : (
        <EmptyNote>
          {label}
          {'\n'}spielt gerade nichts
        </EmptyNote>
      )}
    </Card>
  );
}

/** Windows-Mikrofon stumm schalten. */
export function MicWidget({ height }: WidgetProps) {
  const { audio, press } = useDeck();
  const muted = audio?.mic?.muted ?? false;
  return (
    <Tile
      icon={muted ? 'mic-off' : 'mic'}
      label={audio?.mic ? (muted ? 'Mikro aus' : 'Mikro an') : 'Kein Mikro'}
      sub="Windows"
      active={muted}
      compact={height < 110}
      onPress={() => press({ action: 'mic.toggleMute' })}
    />
  );
}

function deviceIcon(name: string, input: boolean): IconName {
  const n = name.toLowerCase();
  if (/cable|virtual|voicemeeter|potato|steam streaming/.test(n)) return 'git-network-outline';
  if (/kopfh|headset|headphone|earbud|airpods|arctis|hyperx|buds|ear\b|ow810/.test(n)) return 'headset-outline';
  if (input) return /cam|webcam|emeet|logi/.test(n) ? 'videocam-outline' : 'mic-outline';
  if (/hdmi|monitor|display|tv|nvidia|amd high definition|vg2/.test(n)) return 'tv-outline';
  return 'volume-high-outline';
}

function DeviceList({ devices, input }: { devices: OutputDevice[]; input: boolean }) {
  const { press } = useDeck();
  return (
    <ScrollView contentContainerStyle={{ gap: 8 }}>
      {devices.map((d) => (
        <Pressable
          key={d.id}
          onPress={() => !d.default && press({ action: input ? 'audio.setInput' : 'audio.setOutput', target: d.id })}
          accessibilityRole="radio"
          accessibilityState={{ checked: d.default }}
          accessibilityLabel={d.name}
          style={({ pressed }) => [styles.device, d.default && styles.deviceActive, pressed && pressedStyle]}
        >
          <Ionicons name={deviceIcon(d.name, input)} size={22} color={d.default ? colors.bg : colors.accent} />
          <Text style={[styles.deviceName, d.default && { color: colors.bg }]} numberOfLines={2}>
            {d.name}
          </Text>
          {d.default ? <Ionicons name="checkmark-circle" size={20} color={colors.bg} /> : null}
        </Pressable>
      ))}
      {devices.length === 0 ? <EmptyNote>Warte auf Geräte vom PC …</EmptyNote> : null}
    </ScrollView>
  );
}

export function OutputWidget(_: WidgetProps) {
  const { audio } = useDeck();
  return (
    <Card title="Ausgabegerät" hint="Wohin der Ton geht">
      <DeviceList devices={audio?.outputs ?? []} input={false} />
    </Card>
  );
}

export function MicSelectWidget(_: WidgetProps) {
  const { audio } = useDeck();
  return (
    <Card title="Mikrofon" hint="Für Windows, Discord & Co.">
      <DeviceList devices={audio?.inputs ?? []} input />
    </Card>
  );
}

const styles = StyleSheet.create({
  faders: { gap: 6, flexGrow: 1 },
  divider: { width: 1, backgroundColor: colors.line, marginHorizontal: 6 },
  single: { alignItems: 'center', justifyContent: 'center', paddingVertical: 14 },
  device: {
    minHeight: 56,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
    paddingHorizontal: 12,
    paddingVertical: 8,
    borderRadius: radius.button,
    backgroundColor: colors.tileHigh,
  },
  deviceActive: { backgroundColor: colors.accent },
  deviceName: { flex: 1, color: colors.text, fontSize: 14, fontWeight: '600' },
});
