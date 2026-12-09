import Ionicons from '@expo/vector-icons/Ionicons';
import * as Haptics from 'expo-haptics';
import { useKeepAwake } from 'expo-keep-awake';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';

import { DeckContext, DeckData } from './DeckContext';
import { useDialog } from './dialog';
import { AddWidgetSheet, ConfigSheet } from './EditSheets';
import { Grid } from './Grid';
import {
  Layout,
  Rect,
  Tab,
  Widget,
  WidgetConfig,
  WidgetType,
  defaultLayout,
  findFreeSpot,
  loadLayout,
  newId,
  saveLayout,
} from './layout';
import { Command } from './protocol';
import { ConnectionSettings } from './settings';
import { colors } from './theme';
import { pressedStyle } from './ui';
import { Status, useCompanion } from './useCompanion';
import { WIDGETS } from './widgets/registry';

type Props = {
  settings: ConnectionSettings;
  /** Zurück zum Verbinden-Screen, optional mit Fehlermeldung. */
  onLeave: (error?: string) => void;
};

const STATUS_TEXT: Record<Status, string> = {
  connecting: 'Verbinde …',
  connected: 'Verbunden',
  reconnecting: 'Verbindung weg …',
  rejected: 'Abgelehnt',
};

export function DeckScreen({ settings, onLeave }: Props) {
  // Im Browser geht das nur mit HTTPS – dort still ignorieren (iPad: Automatische Sperre aus).
  useKeepAwake(undefined, { suppressDeactivateWarnings: true });
  const companion = useCompanion(settings);
  const dialog = useDialog();
  const { status, pcName, error, send } = companion;
  const online = status === 'connected';

  const [layout, setLayout] = useState<Layout | null>(null);
  const [tabId, setTabId] = useState<string | null>(null);
  const [editing, setEditing] = useState(false);
  const [adding, setAdding] = useState(false);
  const [configuring, setConfiguring] = useState<Widget | null>(null);

  useEffect(() => {
    loadLayout().then((l) => {
      setLayout(l);
      setTabId(l.tabs[0]?.id ?? null);
    });
  }, []);

  useEffect(() => {
    if (status === 'rejected') onLeave(error ?? 'Verbindung abgelehnt');
  }, [status, error, onLeave]);

  /** Befehl schicken + spürbares Feedback. */
  const press = useCallback(
    (cmd: Command) => {
      if (send(cmd)) Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium);
      else Haptics.notificationAsync(Haptics.NotificationFeedbackType.Error);
    },
    [send],
  );

  const deck: DeckData = useMemo(() => ({ ...companion, press }), [companion, press]);

  const tab = layout?.tabs.find((t) => t.id === tabId) ?? layout?.tabs[0];

  // ───── Layout ändern (wird sofort gespeichert) ─────
  const update = (next: Layout) => {
    setLayout(next);
    saveLayout(next);
  };
  const updateTab = (id: string, f: (t: Tab) => Tab) => {
    if (!layout) return;
    update({ ...layout, tabs: layout.tabs.map((t) => (t.id === id ? f(t) : t)) });
  };

  const moveWidget = (id: string, r: Rect) =>
    tab && updateTab(tab.id, (t) => ({ ...t, widgets: t.widgets.map((w) => (w.id === id ? { ...w, ...r } : w)) }));

  const deleteWidget = (id: string) => {
    if (!tab) return;
    const w = tab.widgets.find((x) => x.id === id);
    dialog.alert(`${w ? WIDGETS[w.type].name : 'Widget'} entfernen?`, undefined, [
      { text: 'Abbrechen', style: 'cancel' },
      {
        text: 'Entfernen',
        style: 'destructive',
        onPress: () => updateTab(tab.id, (t) => ({ ...t, widgets: t.widgets.filter((x) => x.id !== id) })),
      },
    ]);
  };

  const addWidget = (type: WidgetType) => {
    if (!tab) return;
    const spec = WIDGETS[type];
    const spot = findFreeSpot(tab, spec.size[0], spec.size[1]) ?? findFreeSpot(tab, spec.min[0], spec.min[1]);
    setAdding(false);
    if (!spot) {
      dialog.alert(
        'Kein Platz',
        `Für „${spec.name}“ ist auf diesem Tab kein Platz frei. Verkleinere oder entferne ein Widget.`,
      );
      return;
    }
    const defaults: Partial<Record<WidgetType, WidgetConfig>> = {
      key: { label: 'Neue Taste', icon: 'keypad-outline' },
      appFader: { target: 'spotify' },
      appSlider: { target: 'spotify' },
      appMute: { target: 'spotify' },
      volumeStep: { target: 'master' },
    };
    const config = defaults[type];
    const widget: Widget = { id: newId(type), type, ...spot, config };
    updateTab(tab.id, (t) => ({ ...t, widgets: [...t.widgets, widget] }));
    if (spec.configurable) setConfiguring(widget);
  };

  const saveConfig = (config: WidgetConfig) => {
    if (!tab || !configuring) return;
    const id = configuring.id;
    updateTab(tab.id, (t) => ({ ...t, widgets: t.widgets.map((w) => (w.id === id ? { ...w, config } : w)) }));
    setConfiguring(null);
  };

  // ───── Tabs ─────
  const addTab = () => {
    if (!layout) return;
    const t: Tab = { id: newId('tab'), name: `Tab ${layout.tabs.length + 1}`, widgets: [] };
    update({ ...layout, tabs: [...layout.tabs, t] });
    setTabId(t.id);
  };

  const tabMenu = (t: Tab) => {
    if (!layout) return;
    const i = layout.tabs.findIndex((x) => x.id === t.id);
    const moveTo = (j: number) => {
      const tabs = [...layout.tabs];
      tabs.splice(i, 1);
      tabs.splice(j, 0, t);
      update({ ...layout, tabs });
    };
    dialog.alert(t.name, 'Was möchtest du mit diesem Tab machen?', [
      {
        text: 'Umbenennen',
        onPress: () =>
          dialog.prompt('Tab umbenennen', t.name, (name) => {
            if (name.trim()) updateTab(t.id, (x) => ({ ...x, name: name.trim() }));
          }),
      },
      ...(i > 0 ? [{ text: 'Nach links', onPress: () => moveTo(i - 1) }] : []),
      ...(i < layout.tabs.length - 1 ? [{ text: 'Nach rechts', onPress: () => moveTo(i + 1) }] : []),
      ...(layout.tabs.length > 1
        ? [
            {
              text: 'Löschen',
              style: 'destructive' as const,
              onPress: () => {
                const tabs = layout.tabs.filter((x) => x.id !== t.id);
                update({ ...layout, tabs });
                setTabId(tabs[Math.max(0, i - 1)].id);
              },
            },
          ]
        : []),
      { text: 'Abbrechen', style: 'cancel' },
    ]);
  };

  const resetLayout = () =>
    dialog.alert('Alles zurücksetzen?', 'Alle Tabs und Widgets werden auf den Anfangszustand gesetzt.', [
      { text: 'Abbrechen', style: 'cancel' },
      {
        text: 'Zurücksetzen',
        style: 'destructive',
        onPress: () => {
          const l = defaultLayout();
          update(l);
          setTabId(l.tabs[0].id);
        },
      },
    ]);

  return (
    <DeckContext.Provider value={deck}>
      <View style={styles.root}>
        {/* Kopfzeile */}
        <View style={styles.header}>
          <View style={styles.status}>
            <Text style={styles.logo}>PadDeck</Text>
            <View
              style={[styles.dot, { backgroundColor: online ? colors.accent : colors.warn }]}
              accessibilityLabel={`${STATUS_TEXT[status]}${pcName ? ` mit ${pcName}` : ''}`}
            />
            {!online ? <Text style={styles.statusText}>{STATUS_TEXT[status]}</Text> : null}
          </View>

          <ScrollView
            horizontal
            showsHorizontalScrollIndicator={false}
            style={{ flex: 1 }}
            contentContainerStyle={styles.tabs}
          >
            {layout?.tabs.map((t) => {
              const active = t.id === tab?.id;
              return (
                <Pressable
                  key={t.id}
                  onPress={() => {
                    if (editing && active) return tabMenu(t);
                    Haptics.selectionAsync();
                    setTabId(t.id);
                  }}
                  onLongPress={() => tabMenu(t)}
                  accessibilityRole="tab"
                  accessibilityState={{ selected: active }}
                  accessibilityHint={editing ? 'Nochmal tippen für Umbenennen, Verschieben, Löschen' : undefined}
                  style={[styles.tab, active && styles.tabActive]}
                >
                  <Text style={[styles.tabText, active && { color: colors.bg }]}>{t.name}</Text>
                  {editing && active ? <Ionicons name="ellipsis-horizontal" size={14} color={colors.bg} /> : null}
                </Pressable>
              );
            })}
            {editing ? (
              <Pressable
                onPress={addTab}
                accessibilityRole="button"
                accessibilityLabel="Tab hinzufügen"
                style={styles.tab}
              >
                <Ionicons name="add" size={18} color={colors.accent} />
              </Pressable>
            ) : null}
          </ScrollView>

          {editing ? (
            <View style={styles.actions}>
              <HeaderButton icon="add" label="Widget" onPress={() => setAdding(true)} />
              <HeaderButton icon="refresh" label="Zurücksetzen" onPress={resetLayout} />
              <HeaderButton icon="checkmark" label="Fertig" primary onPress={() => setEditing(false)} />
            </View>
          ) : (
            <View style={styles.actions}>
              <HeaderButton icon="create-outline" label="Bearbeiten" onPress={() => setEditing(true)} />
              <HeaderButton icon="log-out-outline" label="Trennen" onPress={() => onLeave()} iconOnly />
            </View>
          )}
        </View>

        <View
          style={[styles.main, !online && !editing && { opacity: 0.45 }]}
          pointerEvents={online || editing ? 'auto' : 'none'}
        >
          {tab ? (
            tab.widgets.length === 0 && !editing ? (
              <View style={styles.emptyTab}>
                <Text style={styles.emptyText}>Dieser Tab ist noch leer.</Text>
                <HeaderButton icon="create-outline" label="Bearbeiten" onPress={() => setEditing(true)} />
              </View>
            ) : (
              <Grid
                tab={tab}
                editing={editing}
                onMove={moveWidget}
                onDelete={deleteWidget}
                onConfigure={setConfiguring}
              />
            )
          ) : null}
        </View>

        {adding ? <AddWidgetSheet onPick={addWidget} onClose={() => setAdding(false)} /> : null}
        {configuring ? (
          <ConfigSheet widget={configuring} onSave={saveConfig} onClose={() => setConfiguring(null)} />
        ) : null}
      </View>
    </DeckContext.Provider>
  );
}

function HeaderButton({
  icon,
  label,
  primary,
  iconOnly,
  onPress,
}: {
  icon: keyof typeof Ionicons.glyphMap;
  label: string;
  primary?: boolean;
  iconOnly?: boolean;
  onPress: () => void;
}) {
  return (
    <Pressable
      onPress={onPress}
      accessibilityRole="button"
      accessibilityLabel={label}
      style={({ pressed }) => [
        styles.headerButton,
        primary && { backgroundColor: colors.accent },
        pressed && pressedStyle,
      ]}
    >
      <Ionicons name={icon} size={18} color={primary ? colors.bg : colors.text} />
      {!iconOnly ? <Text style={[styles.headerButtonText, primary && { color: colors.bg }]}>{label}</Text> : null}
    </Pressable>
  );
}

const styles = StyleSheet.create({
  root: { flex: 1, paddingHorizontal: 24, paddingTop: 18, paddingBottom: 24, gap: 14 },
  header: { height: 52, flexDirection: 'row', alignItems: 'center', gap: 14 },
  status: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  logo: { color: colors.text, fontSize: 22, fontWeight: '700', letterSpacing: -0.4 },
  dot: { width: 10, height: 10, borderRadius: 5 },
  statusText: { color: colors.warn, fontSize: 13 },
  tabs: { gap: 4, padding: 4, borderRadius: 14, backgroundColor: colors.tile, alignItems: 'center' },
  tab: {
    height: 40,
    minWidth: 44,
    paddingHorizontal: 18,
    borderRadius: 10,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 6,
  },
  tabActive: { backgroundColor: colors.text },
  tabText: { color: colors.textDim, fontSize: 14, fontWeight: '600' },
  actions: { flexDirection: 'row', gap: 8 },
  headerButton: {
    height: 44,
    minWidth: 44,
    paddingHorizontal: 14,
    borderRadius: 12,
    backgroundColor: colors.tile,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 6,
  },
  headerButtonText: { color: colors.text, fontSize: 14, fontWeight: '600' },
  main: { flex: 1 },
  emptyTab: { flex: 1, alignItems: 'center', justifyContent: 'center', gap: 14 },
  emptyText: { color: colors.textDim, fontSize: 16 },
});
