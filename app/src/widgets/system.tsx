import { useMemo, useState } from 'react';
import { FlatList, Pressable, StyleSheet, Text, View } from 'react-native';

import { useDeck } from '../DeckContext';
import { useDialog } from '../dialog';
import { ProcGroup } from '../protocol';
import { colors } from '../theme';
import { Card, EmptyNote, pressedStyle } from '../ui';
import { WidgetProps } from './types';

const gb = (mbValue: number) => (mbValue / 1024).toFixed(1).replace('.', ',');
const mb = (value: number) => (value >= 1024 ? `${gb(value)} GB` : `${value} MB`);

function uptime(seconds: number) {
  const d = Math.floor(seconds / 86400);
  const h = Math.floor((seconds % 86400) / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  if (d > 0) return `${d} T ${h} Std`;
  if (h > 0) return `${h} Std ${m} Min`;
  return `${m} Min`;
}

/** CPU mit Verlauf, RAM, Laufzeit. */
export function MonitorWidget({ height }: WidgetProps) {
  const { stats, cpuHistory } = useDeck();
  const memPct = stats && stats.memTotal > 0 ? stats.memUsed / stats.memTotal : 0;
  const showHistory = height > 260;
  return (
    <Card title="Auslastung" hint={stats ? `läuft seit ${uptime(stats.uptime)}` : undefined}>
      <View style={{ gap: 8 }}>
        <View style={styles.statHead}>
          <Text style={styles.statLabel}>CPU{stats ? ` · ${stats.cores} Kerne` : ''}</Text>
          <Text style={styles.bigValue}>{stats ? `${Math.round(stats.cpu)}%` : '–'}</Text>
        </View>
        {showHistory ? (
          <View style={styles.history}>
            {cpuHistory.map((v, i) => (
              <View
                key={i}
                style={[
                  styles.historyBar,
                  {
                    height: `${Math.max(2, Math.min(100, v))}%`,
                    backgroundColor: v > 85 ? colors.warn : colors.accent,
                  },
                ]}
              />
            ))}
          </View>
        ) : null}
      </View>
      <View style={{ gap: 8 }}>
        <View style={styles.statHead}>
          <Text style={styles.statLabel}>Arbeitsspeicher</Text>
          <Text style={styles.midValue}>{stats ? `${gb(stats.memUsed)} / ${gb(stats.memTotal)} GB` : '–'}</Text>
        </View>
        <View style={styles.barTrack}>
          <View
            style={[
              styles.barFill,
              { width: `${memPct * 100}%`, backgroundColor: memPct > 0.9 ? colors.warn : colors.accent },
            ]}
          />
        </View>
      </View>
    </Card>
  );
}

type SortBy = 'cpu' | 'memory';

/** Prozessliste wie im Task-Manager, mit Beenden. */
export function ProcessesWidget({ width }: WidgetProps) {
  const { stats, press } = useDeck();
  const dialog = useDialog();
  const [sortBy, setSortBy] = useState<SortBy>('cpu');
  const narrow = width < 420;

  const processes = useMemo(() => {
    const list = [...(stats?.processes ?? [])];
    list.sort((a, b) => (sortBy === 'cpu' ? b.cpu - a.cpu || b.memory - a.memory : b.memory - a.memory));
    return list.slice(0, 40);
  }, [stats, sortBy]);

  const confirmKill = (p: ProcGroup) => {
    dialog.alert(
      `${p.name} beenden?`,
      p.count > 1
        ? `Alle ${p.count} Prozesse von ${p.name} werden sofort beendet. Nicht gespeicherte Arbeit geht verloren.`
        : `${p.name} wird sofort beendet. Nicht gespeicherte Arbeit geht verloren.`,
      [
        { text: 'Abbrechen', style: 'cancel' },
        { text: 'Beenden', style: 'destructive', onPress: () => press({ action: 'process.kill', target: p.id }) },
      ],
    );
  };

  return (
    <Card
      title="Prozesse"
      right={
        <View style={styles.segment}>
          {(['cpu', 'memory'] as SortBy[]).map((key) => (
            <Pressable
              key={key}
              onPress={() => setSortBy(key)}
              accessibilityRole="button"
              accessibilityState={{ selected: sortBy === key }}
              style={[styles.segmentItem, sortBy === key && styles.segmentActive]}
            >
              <Text style={[styles.segmentText, sortBy === key && { color: colors.bg }]}>
                {key === 'cpu' ? 'CPU' : 'RAM'}
              </Text>
            </Pressable>
          ))}
        </View>
      }
    >
      <FlatList
        data={processes}
        keyExtractor={(p) => p.id}
        ItemSeparatorComponent={() => <View style={styles.sep} />}
        ListEmptyComponent={<EmptyNote>Warte auf Daten vom PC …</EmptyNote>}
        renderItem={({ item: p }) => (
          <View style={styles.procRow}>
            <View style={{ flex: 1, flexDirection: 'row', alignItems: 'center', gap: 8 }}>
              <Text style={styles.procName} numberOfLines={1}>
                {p.name}
              </Text>
              {p.count > 1 ? <Text style={styles.count}>×{p.count}</Text> : null}
            </View>
            <Text style={[styles.procNum, p.cpu > 20 && { color: colors.warn }]}>{p.cpu.toFixed(1)}%</Text>
            {!narrow ? <Text style={styles.procNum}>{mb(p.memory)}</Text> : null}
            <View style={{ width: narrow ? 76 : 100, alignItems: 'flex-end' }}>
              {p.killable ? (
                <Pressable
                  onPress={() => confirmKill(p)}
                  accessibilityRole="button"
                  accessibilityLabel={`${p.name} beenden`}
                  style={({ pressed }) => [styles.killButton, pressed && pressedStyle]}
                >
                  <Text style={styles.killText}>Beenden</Text>
                </Pressable>
              ) : (
                <Text style={styles.protectedText}>System</Text>
              )}
            </View>
          </View>
        )}
      />
    </Card>
  );
}

const styles = StyleSheet.create({
  statHead: { flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center' },
  statLabel: { color: colors.textDim, fontSize: 14 },
  bigValue: { color: colors.text, fontSize: 30, fontWeight: '700' },
  midValue: { color: colors.text, fontSize: 15, fontWeight: '600' },
  history: {
    height: 64,
    flexDirection: 'row',
    alignItems: 'flex-end',
    gap: 3,
    backgroundColor: colors.tileHigh,
    borderRadius: 10,
    padding: 6,
  },
  historyBar: { flex: 1, borderRadius: 2, opacity: 0.9 },
  barTrack: { height: 12, borderRadius: 6, backgroundColor: colors.tileHigh, overflow: 'hidden' },
  barFill: { height: '100%', borderRadius: 6 },

  segment: { flexDirection: 'row', backgroundColor: colors.tileHigh, borderRadius: 10, padding: 3 },
  segmentItem: { height: 34, paddingHorizontal: 14, borderRadius: 8, justifyContent: 'center' },
  segmentActive: { backgroundColor: colors.text },
  segmentText: { color: colors.textDim, fontSize: 13, fontWeight: '600' },
  sep: { height: 1, backgroundColor: colors.tileHigh },
  procRow: { flexDirection: 'row', alignItems: 'center', minHeight: 52 },
  procName: { color: colors.text, fontSize: 15, flexShrink: 1 },
  count: { color: colors.textMute, fontSize: 12 },
  procNum: { width: 72, textAlign: 'right', color: colors.textDim, fontSize: 14, fontVariant: ['tabular-nums'] },
  killButton: {
    height: 40,
    paddingHorizontal: 12,
    borderRadius: 10,
    borderWidth: 1,
    borderColor: colors.warn,
    justifyContent: 'center',
  },
  killText: { color: colors.warn, fontSize: 13, fontWeight: '600' },
  protectedText: { color: colors.textMute, fontSize: 12 },
});
