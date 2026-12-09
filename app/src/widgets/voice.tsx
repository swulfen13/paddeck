import Ionicons from '@expo/vector-icons/Ionicons';
import { Pressable, StyleSheet, Text, View } from 'react-native';

import { useDeck } from '../DeckContext';
import { colors, radius } from '../theme';
import { pressedStyle } from '../ui';
import { useVoice } from '../useVoice';
import { WidgetProps } from './types';

/** Großer Mikro-Knopf: Befehl sagen, darunter was verstanden wurde. */
export function VoiceWidget({ width, height }: WidgetProps) {
  const deck = useDeck();
  const v = useVoice(deck);
  const small = width < 140 || height < 140;
  const disabled = !deck.voice?.available;
  const active = v.status === 'listening';
  const result = deck.voice?.say;
  const heard = deck.voice?.heard;

  return (
    <Pressable
      onPress={v.listen}
      disabled={disabled}
      accessibilityRole="button"
      accessibilityLabel={`Sprachbefehl: ${v.label}`}
      style={({ pressed }) => [
        styles.root,
        active && styles.active,
        disabled && { opacity: 0.5 },
        pressed && pressedStyle,
      ]}
    >
      <View style={[styles.ring, active && { borderColor: colors.bg, transform: [{ scale: 1 + Math.min(v.level * 6, 0.35) }] }]}>
        <Ionicons
          name={v.status === 'thinking' ? 'ellipsis-horizontal' : active ? 'mic' : 'mic-outline'}
          size={small ? 26 : 34}
          color={active ? colors.bg : colors.accent}
        />
      </View>
      {!small ? (
        <>
          <Text style={[styles.label, active && { color: colors.bg }]} numberOfLines={2}>
            {v.busy || v.status !== 'idle' || !result ? v.label : result}
          </Text>
          {heard && !v.busy ? (
            <Text style={[styles.heard, deck.voice?.ok === false && { color: colors.warn }]} numberOfLines={2}>
              „{heard}“
            </Text>
          ) : null}
        </>
      ) : null}
    </Pressable>
  );
}

const styles = StyleSheet.create({
  root: {
    flex: 1,
    backgroundColor: colors.tile,
    borderRadius: radius.tile,
    alignItems: 'center',
    justifyContent: 'center',
    padding: 12,
    gap: 8,
  },
  active: { backgroundColor: colors.accent },
  ring: {
    width: 64,
    height: 64,
    borderRadius: 32,
    borderWidth: 2,
    borderColor: colors.line,
    alignItems: 'center',
    justifyContent: 'center',
  },
  label: { color: colors.text, fontSize: 15, fontWeight: '600', textAlign: 'center' },
  heard: { color: colors.textDim, fontSize: 13, textAlign: 'center' },
});
