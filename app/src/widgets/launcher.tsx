import Ionicons from '@expo/vector-icons/Ionicons';
import * as Haptics from 'expo-haptics';
import { useEffect, useMemo, useState } from 'react';
import { FlatList, Pressable, ScrollView, StyleSheet, Text, TextInput, View } from 'react-native';

import { useDeck } from '../DeckContext';
import { LaunchItem } from '../protocol';
import { loadFavorites, saveFavorites } from '../settings';
import { colors, radius } from '../theme';
import { Card, EmptyNote, badgeColor, initial, pressedStyle } from '../ui';
import { WidgetProps } from './types';

/** Alles aus dem Startmenü starten, mit Suche und angepinnten Favoriten. */
export function LauncherWidget({ width }: WidgetProps) {
  const { launcher: items, press } = useDeck();
  const [query, setQuery] = useState('');
  const [favorites, setFavorites] = useState<string[]>([]);
  const columns = Math.max(1, Math.floor((width - 32 + 10) / 260));

  useEffect(() => {
    loadFavorites().then(setFavorites);
  }, []);

  const toggleFavorite = (id: string) => {
    Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Light);
    setFavorites((prev) => {
      const next = prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id];
      saveFavorites(next);
      return next;
    });
  };

  const favoriteItems = useMemo(
    () => favorites.map((id) => items.find((i) => i.id === id)).filter((i): i is LaunchItem => !!i),
    [favorites, items],
  );

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items;
    return items.filter((i) => i.name.toLowerCase().includes(q) || i.folder.toLowerCase().includes(q));
  }, [items, query]);

  const launch = (item: LaunchItem) => press({ action: 'app.launch', target: item.id });

  return (
    <Card title="Programme starten" hint="Stern = oben anpinnen">
      {favoriteItems.length > 0 && !query ? (
        <ScrollView horizontal showsHorizontalScrollIndicator={false} contentContainerStyle={styles.favRow}>
          {favoriteItems.map((item) => (
            <Pressable
              key={item.id}
              onPress={() => launch(item)}
              onLongPress={() => toggleFavorite(item.id)}
              accessibilityRole="button"
              accessibilityLabel={`${item.name} starten`}
              accessibilityHint="Lange drücken zum Entfernen aus den Favoriten"
              style={({ pressed }) => [styles.favTile, pressed && pressedStyle]}
            >
              <View style={[styles.badge, styles.badgeBig, { backgroundColor: badgeColor(item.name) }]}>
                <Text style={[styles.badgeText, { fontSize: 22 }]}>{initial(item.name)}</Text>
              </View>
              <Text style={styles.favName} numberOfLines={2}>
                {item.name}
              </Text>
            </Pressable>
          ))}
        </ScrollView>
      ) : null}

      <View style={styles.search}>
        <Ionicons name="search" size={18} color={colors.textMute} />
        <TextInput
          value={query}
          onChangeText={setQuery}
          placeholder={`${items.length} Programme durchsuchen`}
          placeholderTextColor={colors.textMute}
          autoCorrect={false}
          autoCapitalize="none"
          clearButtonMode="while-editing"
          style={styles.searchInput}
        />
      </View>

      <FlatList
        key={columns}
        data={filtered}
        keyExtractor={(i) => i.id}
        numColumns={columns}
        columnWrapperStyle={columns > 1 ? { gap: 10 } : undefined}
        contentContainerStyle={{ gap: 10, paddingBottom: 8 }}
        keyboardShouldPersistTaps="handled"
        ListEmptyComponent={
          <EmptyNote>{items.length ? 'Nichts gefunden.' : 'Warte auf das Startmenü vom PC …'}</EmptyNote>
        }
        renderItem={({ item }) => {
          const fav = favorites.includes(item.id);
          return (
            <View style={[styles.appRow, { maxWidth: `${100 / columns}%` }]}>
              <Pressable
                onPress={() => launch(item)}
                accessibilityRole="button"
                accessibilityLabel={`${item.name} starten`}
                style={({ pressed }) => [styles.appMain, pressed && pressedStyle]}
              >
                <View style={[styles.badge, { backgroundColor: badgeColor(item.name) }]}>
                  <Text style={styles.badgeText}>{initial(item.name)}</Text>
                </View>
                <View style={{ flex: 1 }}>
                  <Text style={styles.appName} numberOfLines={1}>
                    {item.name}
                  </Text>
                  {item.folder ? (
                    <Text style={styles.appFolder} numberOfLines={1}>
                      {item.folder}
                    </Text>
                  ) : null}
                </View>
              </Pressable>
              <Pressable
                onPress={() => toggleFavorite(item.id)}
                accessibilityRole="button"
                accessibilityLabel={fav ? `${item.name} nicht mehr anpinnen` : `${item.name} anpinnen`}
                style={styles.star}
              >
                <Ionicons
                  name={fav ? 'star' : 'star-outline'}
                  size={20}
                  color={fav ? colors.accent : colors.textMute}
                />
              </Pressable>
            </View>
          );
        }}
      />
    </Card>
  );
}

const styles = StyleSheet.create({
  favRow: { gap: 10 },
  favTile: {
    width: 100,
    height: 108,
    borderRadius: 16,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
    gap: 8,
    padding: 8,
  },
  favName: { color: colors.text, fontSize: 12, fontWeight: '600', textAlign: 'center' },
  search: {
    height: 48,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
    paddingHorizontal: 14,
    borderRadius: radius.button,
    backgroundColor: colors.bg,
    borderWidth: 1,
    borderColor: colors.line,
  },
  searchInput: { flex: 1, color: colors.text, fontSize: 16, height: '100%' },
  appRow: { flex: 1, flexDirection: 'row', alignItems: 'center', backgroundColor: '#1F2227', borderRadius: 14 },
  appMain: { flex: 1, flexDirection: 'row', alignItems: 'center', gap: 12, padding: 10 },
  appName: { color: colors.text, fontSize: 15, fontWeight: '600' },
  appFolder: { color: colors.textMute, fontSize: 12 },
  star: { width: 48, height: 56, alignItems: 'center', justifyContent: 'center' },
  badge: { width: 40, height: 40, borderRadius: 11, alignItems: 'center', justifyContent: 'center' },
  badgeBig: { width: 52, height: 52, borderRadius: 14 },
  badgeText: { color: colors.text, fontSize: 17, fontWeight: '700' },
});
