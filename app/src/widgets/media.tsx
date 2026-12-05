import Ionicons from '@expo/vector-icons/Ionicons';
import { useEffect, useState } from 'react';
import { Image, Pressable, StyleSheet, Text, View } from 'react-native';

import { useDeck } from '../DeckContext';
import { trackKey } from '../protocol';
import { colors } from '../theme';
import { Card, IconName, pressedStyle } from '../ui';
import { WidgetProps } from './types';

/** Albumcover des aktuellen Songs (oder null, solange keins da ist). */
export function useCoverUri(): string | null {
  const { media, cover } = useDeck();
  if (!media || !cover?.uri) return null;
  return cover.key === trackKey(media) ? cover.uri : null;
}

/** Läuft gerade: Cover, Titel, Steuerung, Herz für Spotify-Lieblingssongs. */
export function NowPlayingWidget({ width, height }: WidgetProps) {
  const { media, press } = useDeck();
  const coverUri = useCoverUri();
  const [liked, setLiked] = useState(false);

  useEffect(() => {
    if (!liked) return;
    const t = setTimeout(() => setLiked(false), 1500);
    return () => clearTimeout(t);
  }, [liked]);

  const coverSize = Math.max(56, Math.min(height - 120, width * 0.42, 220));
  const small = width < 300;

  return (
    <Card padded>
      <View style={styles.row}>
        <View style={[styles.cover, { width: coverSize, height: coverSize }]}>
          {coverUri ? (
            <Image source={{ uri: coverUri }} style={StyleSheet.absoluteFill} resizeMode="cover" />
          ) : (
            <Ionicons name="musical-notes-outline" size={coverSize * 0.4} color="#5C6270" />
          )}
        </View>
        <View style={{ flex: 1, gap: 4 }}>
          <Text style={styles.source} numberOfLines={1}>
            {media ? `${media.app || 'Medien'} · ${media.playing ? 'läuft' : 'pausiert'}` : 'Nichts läuft gerade'}
          </Text>
          <Text style={[styles.title, small && { fontSize: 17 }]} numberOfLines={2}>
            {media?.title || '–'}
          </Text>
          <Text style={styles.artist} numberOfLines={1}>
            {media?.artist || ' '}
          </Text>
        </View>
      </View>
      <View style={{ flex: 1 }} />
      <View style={styles.transport}>
        <Round icon="play-skip-back" label="Zurück" onPress={() => press({ action: 'media.previous' })} />
        <Round
          icon={media?.playing ? 'pause' : 'play'}
          label={media?.playing ? 'Pause' : 'Play'}
          big
          onPress={() => press({ action: 'media.playPause' })}
        />
        <Round icon="play-skip-forward" label="Weiter" onPress={() => press({ action: 'media.next' })} />
        <Round
          icon={liked ? 'heart' : 'heart-outline'}
          label="Song in Spotify liken"
          tint={liked ? colors.accent : undefined}
          onPress={() => {
            press({ action: 'spotify.like' });
            setLiked(true);
          }}
        />
      </View>
    </Card>
  );
}

function Round({
  icon,
  label,
  big,
  tint,
  onPress,
}: {
  icon: IconName;
  label: string;
  big?: boolean;
  tint?: string;
  onPress: () => void;
}) {
  return (
    <Pressable
      onPress={onPress}
      accessibilityRole="button"
      accessibilityLabel={label}
      style={({ pressed }) => [big ? styles.play : styles.skip, pressed && pressedStyle]}
    >
      <Ionicons name={icon} size={big ? 28 : 22} color={tint ?? (big ? colors.bg : colors.text)} />
    </Pressable>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: 'row', alignItems: 'center', gap: 16 },
  cover: {
    borderRadius: 14,
    backgroundColor: '#2A2E36',
    alignItems: 'center',
    justifyContent: 'center',
    overflow: 'hidden',
  },
  source: { color: colors.textMute, fontSize: 12 },
  title: { color: colors.text, fontSize: 20, fontWeight: '700' },
  artist: { color: colors.textDim, fontSize: 15 },
  transport: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  skip: {
    width: 48,
    height: 48,
    borderRadius: 14,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
  },
  play: {
    width: 64,
    height: 64,
    borderRadius: 20,
    backgroundColor: colors.accent,
    alignItems: 'center',
    justifyContent: 'center',
  },
});
