import Ionicons from '@expo/vector-icons/Ionicons';
import { useMemo, useState } from 'react';
import { FlatList, Image, Pressable, StyleSheet, Text, TextInput, View } from 'react-native';

import { useDeck } from '../DeckContext';
import { Playlist } from '../protocol';
import { colors, radius } from '../theme';
import { Card, EmptyNote, pressedStyle } from '../ui';
import { WidgetProps } from './types';

export const SPOTIFY_REDIRECT = 'http://127.0.0.1:39872/callback';

/** Einrichtung / Anmeldung, solange Spotify nicht verbunden ist. */
export function SpotifySetup({ compact }: { compact?: boolean }) {
  const { spotify, press } = useDeck();
  const [clientId, setClientId] = useState('');
  const [editing, setEditing] = useState(false);
  const status = spotify?.status ?? 'setup';
  const savedId = spotify?.clientId;
  const showInput = status === 'setup' || editing || !savedId;

  if (compact) {
    return (
      <View style={styles.compactSetup}>
        <Ionicons name="musical-notes-outline" size={22} color={colors.textMute} />
        <Text style={styles.compactText}>Spotify im Playlists-Widget verbinden</Text>
      </View>
    );
  }

  return (
    <View style={styles.setup}>
      {showInput ? (
        <>
          <Text style={styles.setupTitle}>Spotify einmalig verbinden</Text>
          <Text style={styles.step}>
            1. Am PC developer.spotify.com/dashboard öffnen → „Create app“ (braucht Premium).
          </Text>
          <Text style={styles.step}>2. Als Redirect-URI eintragen und „Web API“ ankreuzen:</Text>
          <Text selectable style={styles.code}>
            {SPOTIFY_REDIRECT}
          </Text>
          <Text style={styles.step}>3. Die Client-ID der App hier einfügen:</Text>
          <View style={styles.inputRow}>
            <TextInput
              value={clientId}
              onChangeText={(t) => setClientId(t.trim())}
              placeholder="Client-ID (32 Zeichen)"
              placeholderTextColor={colors.textMute}
              autoCapitalize="none"
              autoCorrect={false}
              style={styles.input}
            />
            <Pressable
              disabled={clientId.length < 16}
              onPress={() => {
                press({ action: 'spotify.connect', target: clientId });
                setEditing(false);
              }}
              accessibilityRole="button"
              style={({ pressed }) => [
                styles.button,
                clientId.length < 16 && { opacity: 0.4 },
                pressed && pressedStyle,
              ]}
            >
              <Text style={styles.buttonText}>Verbinden</Text>
            </Pressable>
          </View>
        </>
      ) : (
        <>
          <Ionicons name="log-in-outline" size={32} color={colors.accent} />
          <Text style={styles.setupTitle}>
            {status === 'error' ? 'Spotify hat ein Problem' : 'Bei Spotify anmelden'}
          </Text>
          <View style={styles.inputRow}>
            <Pressable
              onPress={() => press({ action: 'spotify.connect', target: savedId })}
              accessibilityRole="button"
              style={({ pressed }) => [styles.button, pressed && pressedStyle]}
            >
              <Text style={styles.buttonText}>Anmelden am PC</Text>
            </Pressable>
            {status === 'error' ? (
              <Pressable
                onPress={() => press({ action: 'spotify.refresh' })}
                accessibilityRole="button"
                style={({ pressed }) => [styles.button, styles.secondary, pressed && pressedStyle]}
              >
                <Text style={[styles.buttonText, { color: colors.text }]}>Nochmal laden</Text>
              </Pressable>
            ) : null}
            <Pressable
              onPress={() => setEditing(true)}
              accessibilityRole="button"
              style={({ pressed }) => [styles.button, styles.secondary, pressed && pressedStyle]}
            >
              <Text style={[styles.buttonText, { color: colors.text }]}>Andere Client-ID</Text>
            </Pressable>
          </View>
        </>
      )}
      {spotify?.message ? <Text style={styles.message}>{spotify.message}</Text> : null}
    </View>
  );
}

/** Alle deine Playlists als Cover-Raster – antippen spielt sie in Spotify ab. */
export function PlaylistsWidget({ width, height }: WidgetProps) {
  const { spotify, press } = useDeck();
  const [shuffle, setShuffle] = useState(false);
  const [query, setQuery] = useState('');
  const columns = Math.max(1, Math.floor((width - 32 + 10) / 140));
  const ready = spotify?.status === 'ready';

  const list = useMemo(() => {
    const q = query.trim().toLowerCase();
    const all = spotify?.playlists ?? [];
    return q ? all.filter((p) => p.name.toLowerCase().includes(q)) : all;
  }, [spotify, query]);

  return (
    <Card
      title="Playlists"
      right={
        ready ? (
          <View style={styles.headRow}>
            <Pressable
              onPress={() => setShuffle((s) => !s)}
              accessibilityRole="switch"
              accessibilityState={{ checked: shuffle }}
              accessibilityLabel="Zufällig abspielen"
              style={[styles.smallButton, shuffle && { backgroundColor: colors.accent }]}
            >
              <Ionicons name="shuffle" size={18} color={shuffle ? colors.bg : colors.text} />
            </Pressable>
            <Pressable
              onPress={() => press({ action: 'spotify.refresh' })}
              accessibilityRole="button"
              accessibilityLabel="Playlists neu laden"
              style={styles.smallButton}
            >
              <Ionicons name="refresh" size={18} color={colors.text} />
            </Pressable>
          </View>
        ) : undefined
      }
    >
      {!spotify ? (
        <EmptyNote>Warte auf die Companion …</EmptyNote>
      ) : !ready ? (
        <SpotifySetup />
      ) : (
        <>
          {spotify.message ? <Text style={styles.message}>{spotify.message}</Text> : null}
          {height > 300 ? (
            <View style={styles.search}>
              <Ionicons name="search" size={16} color={colors.textMute} />
              <TextInput
                value={query}
                onChangeText={setQuery}
                placeholder={`${spotify.playlists.length} Playlists durchsuchen`}
                placeholderTextColor={colors.textMute}
                autoCorrect={false}
                clearButtonMode="while-editing"
                style={styles.searchInput}
              />
            </View>
          ) : null}
          <FlatList
            key={columns}
            data={list}
            keyExtractor={(p) => p.uri}
            numColumns={columns}
            columnWrapperStyle={columns > 1 ? { gap: 10 } : undefined}
            contentContainerStyle={{ gap: 10, paddingBottom: 8 }}
            keyboardShouldPersistTaps="handled"
            ListEmptyComponent={<EmptyNote>Keine Playlists gefunden.</EmptyNote>}
            renderItem={({ item }) => (
              <PlaylistTile
                playlist={item}
                style={{ maxWidth: `${100 / columns}%` }}
                onPress={() => press({ action: 'spotify.play', target: item.uri, value: shuffle ? 1 : 0 })}
              />
            )}
          />
        </>
      )}
    </Card>
  );
}

function PlaylistTile({ playlist, onPress, style }: { playlist: Playlist; onPress: () => void; style?: object }) {
  return (
    <Pressable
      onPress={onPress}
      accessibilityRole="button"
      accessibilityLabel={`${playlist.name} abspielen`}
      style={({ pressed }) => [styles.tile, style, pressed && pressedStyle]}
    >
      <View style={styles.tileCover}>
        {playlist.image ? (
          <Image source={{ uri: playlist.image }} style={StyleSheet.absoluteFill} resizeMode="cover" />
        ) : (
          <Ionicons name="musical-notes" size={32} color={colors.textMute} />
        )}
      </View>
      <Text style={styles.tileName} numberOfLines={1}>
        {playlist.name}
      </Text>
      <Text style={styles.tileSub} numberOfLines={1}>
        {playlist.tracks ? `${playlist.tracks} Songs` : playlist.owner}
      </Text>
    </Pressable>
  );
}

/** Eine feste Playlist auf einer Taste. */
export function PlaylistButtonWidget({ widget, width, height }: WidgetProps) {
  const { spotify, press } = useDeck();
  const c = widget.config ?? {};
  const current = spotify?.playlists.find((p) => p.uri === c.target);
  const image = current?.image ?? c.image;
  const name = current?.name ?? c.label;
  const small = Math.min(width, height) < 130;

  if (!c.target) {
    return (
      <View style={[styles.button1, styles.center]}>
        <Ionicons name="musical-notes-outline" size={24} color={colors.textMute} />
        <Text style={styles.hint}>Zahnrad → Playlist wählen</Text>
      </View>
    );
  }

  return (
    <Pressable
      onPress={() => press({ action: 'spotify.play', target: c.target!, value: c.shuffle ? 1 : 0 })}
      accessibilityRole="button"
      accessibilityLabel={`${name ?? 'Playlist'} abspielen`}
      style={({ pressed }) => [styles.button1, pressed && pressedStyle]}
    >
      {image ? <Image source={{ uri: image }} style={StyleSheet.absoluteFill} resizeMode="cover" /> : null}
      <View style={styles.shade} />
      <View style={styles.button1Bottom}>
        <Text style={[styles.button1Name, small && { fontSize: 12 }]} numberOfLines={2}>
          {name ?? 'Playlist'}
        </Text>
        <Ionicons name={c.shuffle ? 'shuffle' : 'play'} size={small ? 16 : 20} color={colors.accent} />
      </View>
    </Pressable>
  );
}

const styles = StyleSheet.create({
  headRow: { flexDirection: 'row', gap: 6 },
  smallButton: {
    width: 40,
    height: 40,
    borderRadius: 12,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
  },
  setup: { flex: 1, gap: 10, justifyContent: 'center' },
  setupTitle: { color: colors.text, fontSize: 18, fontWeight: '700' },
  step: { color: colors.textDim, fontSize: 14, lineHeight: 20 },
  code: {
    color: colors.accent,
    fontSize: 14,
    fontFamily: 'Menlo',
    backgroundColor: colors.bg,
    padding: 10,
    borderRadius: 10,
    overflow: 'hidden',
  },
  inputRow: { flexDirection: 'row', gap: 10, flexWrap: 'wrap' },
  input: {
    flex: 1,
    minWidth: 200,
    height: 48,
    borderRadius: radius.button,
    borderWidth: 1,
    borderColor: colors.line,
    backgroundColor: colors.bg,
    color: colors.text,
    paddingHorizontal: 12,
    fontSize: 15,
  },
  button: {
    height: 48,
    paddingHorizontal: 18,
    borderRadius: radius.button,
    backgroundColor: colors.accent,
    justifyContent: 'center',
  },
  secondary: { backgroundColor: colors.tileHigh },
  buttonText: { color: colors.bg, fontSize: 15, fontWeight: '700' },
  message: { color: colors.warn, fontSize: 13 },
  compactSetup: { flex: 1, alignItems: 'center', justifyContent: 'center', gap: 6, padding: 8 },
  compactText: { color: colors.textMute, fontSize: 12, textAlign: 'center' },
  search: {
    height: 42,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
    paddingHorizontal: 12,
    borderRadius: radius.button,
    backgroundColor: colors.bg,
    borderWidth: 1,
    borderColor: colors.line,
  },
  searchInput: { flex: 1, color: colors.text, fontSize: 15, height: '100%' },
  tile: { flex: 1, gap: 6 },
  tileCover: {
    aspectRatio: 1,
    borderRadius: 14,
    backgroundColor: colors.tileHigh,
    overflow: 'hidden',
    alignItems: 'center',
    justifyContent: 'center',
  },
  tileName: { color: colors.text, fontSize: 13, fontWeight: '600' },
  tileSub: { color: colors.textMute, fontSize: 11 },
  button1: { flex: 1, borderRadius: radius.tile, backgroundColor: colors.tile, overflow: 'hidden' },
  center: { alignItems: 'center', justifyContent: 'center', gap: 6, padding: 8 },
  hint: { color: colors.textMute, fontSize: 12, textAlign: 'center' },
  shade: { position: 'absolute', left: 0, right: 0, top: 0, bottom: 0, backgroundColor: 'rgba(0,0,0,0.35)' },
  button1Bottom: {
    position: 'absolute',
    left: 10,
    right: 10,
    bottom: 10,
    flexDirection: 'row',
    alignItems: 'flex-end',
    justifyContent: 'space-between',
    gap: 6,
  },
  button1Name: { flex: 1, color: '#fff', fontSize: 15, fontWeight: '800' },
});
