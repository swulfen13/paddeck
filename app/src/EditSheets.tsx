import Ionicons from '@expo/vector-icons/Ionicons';
import { useState } from 'react';
import { Image, Modal, Pressable, ScrollView, StyleSheet, Text, TextInput, View } from 'react-native';

import { useDeck } from './DeckContext';
import { Widget, WidgetConfig, WidgetType } from './layout';
import { colors, radius } from './theme';
import { IconName, pressedStyle } from './ui';
import { KEY_ACTIONS } from './widgets/controls';
import { WIDGETS, WIDGET_ORDER } from './widgets/registry';

function Sheet({ title, onClose, children }: { title: string; onClose: () => void; children: React.ReactNode }) {
  return (
    <Modal transparent animationType="fade" supportedOrientations={['landscape', 'portrait']} onRequestClose={onClose}>
      <View style={styles.backdrop}>
        <View style={styles.sheet}>
          <View style={styles.sheetHead}>
            <Text style={styles.sheetTitle}>{title}</Text>
            <Pressable onPress={onClose} accessibilityRole="button" accessibilityLabel="Schließen" style={styles.close}>
              <Ionicons name="close" size={22} color={colors.text} />
            </Pressable>
          </View>
          {children}
        </View>
      </View>
    </Modal>
  );
}

/** Katalog aller Widgets zum Hinzufügen. */
export function AddWidgetSheet({ onPick, onClose }: { onPick: (type: WidgetType) => void; onClose: () => void }) {
  return (
    <Sheet title="Widget hinzufügen" onClose={onClose}>
      <ScrollView contentContainerStyle={styles.catalog}>
        {WIDGET_ORDER.map((type) => {
          const spec = WIDGETS[type];
          return (
            <Pressable
              key={type}
              onPress={() => onPick(type)}
              accessibilityRole="button"
              accessibilityLabel={`${spec.name} hinzufügen`}
              style={({ pressed }) => [styles.catalogItem, pressed && pressedStyle]}
            >
              <Ionicons name={spec.icon} size={26} color={colors.accent} />
              <View style={{ flex: 1 }}>
                <Text style={styles.itemName}>{spec.name}</Text>
                <Text style={styles.itemDesc} numberOfLines={2}>
                  {spec.description}
                </Text>
              </View>
              <Text style={styles.itemSize}>
                {spec.size[0]}×{spec.size[1]}
              </Text>
            </Pressable>
          );
        })}
      </ScrollView>
    </Sheet>
  );
}

const ICONS: IconName[] = [
  'keypad-outline',
  'logo-discord',
  'headset-outline',
  'mic-off-outline',
  'heart-outline',
  'musical-notes-outline',
  'play-outline',
  'play-skip-forward-outline',
  'crop-outline',
  'camera-outline',
  'desktop-outline',
  'folder-open-outline',
  'speedometer-outline',
  'swap-horizontal-outline',
  'grid-outline',
  'game-controller-outline',
  'globe-outline',
  'chatbubble-outline',
  'lock-closed-outline',
  'moon-outline',
  'flash-outline',
  'happy-outline',
  'code-slash-outline',
  'terminal-outline',
  'cut-outline',
  'shuffle-outline',
  'volume-high-outline',
  'star-outline',
];

type PickItem = { id: string; label: string; sub?: string; image?: string | null };

/** Durchsuchbare Auswahlliste (Apps, Programme, Sounds, Playlists, Geräte). */
function PickList({
  items,
  selected,
  onPick,
  searchable,
  empty,
}: {
  items: PickItem[];
  selected?: string;
  onPick: (item: PickItem) => void;
  searchable?: boolean;
  empty: string;
}) {
  const [q, setQ] = useState('');
  const shown = q ? items.filter((i) => i.label.toLowerCase().includes(q.toLowerCase())) : items;
  return (
    <View style={{ gap: 8, flexShrink: 1 }}>
      {searchable ? (
        <TextInput
          value={q}
          onChangeText={setQ}
          placeholder="Suchen …"
          placeholderTextColor={colors.textMute}
          autoCorrect={false}
          style={styles.input}
        />
      ) : null}
      <ScrollView
        style={{ maxHeight: 300 }}
        contentContainerStyle={styles.pickGrid}
        keyboardShouldPersistTaps="handled"
      >
        {shown.map((item) => {
          const active = item.id === selected;
          return (
            <Pressable
              key={item.id}
              onPress={() => onPick(item)}
              accessibilityRole="radio"
              accessibilityState={{ checked: active }}
              style={[styles.pickItem, active && { backgroundColor: colors.accent }]}
            >
              {item.image ? <Image source={{ uri: item.image }} style={styles.pickImage} /> : null}
              <View style={{ flex: 1 }}>
                <Text style={[styles.pickLabel, active && { color: colors.bg }]} numberOfLines={1}>
                  {item.label}
                </Text>
                {item.sub ? (
                  <Text style={[styles.pickSub, active && { color: colors.bg }]} numberOfLines={1}>
                    {item.sub}
                  </Text>
                ) : null}
              </View>
            </Pressable>
          );
        })}
        {shown.length === 0 ? <Text style={styles.pickSub}>{empty}</Text> : null}
      </ScrollView>
    </View>
  );
}

const APP_TYPES = ['appFader', 'appSlider', 'appMute', 'volumeStep'];

/** Einstellungen je nach Widget-Art. */
export function ConfigSheet({
  widget,
  onSave,
  onClose,
}: {
  widget: Widget;
  onSave: (config: WidgetConfig) => void;
  onClose: () => void;
}) {
  const { audio, launcher, soundboard, spotify } = useDeck();
  const [c, setC] = useState<WidgetConfig>(widget.config ?? {});
  const set = (patch: Partial<WidgetConfig>) => setC((prev) => ({ ...prev, ...patch }));
  const title = WIDGETS[widget.type].name;

  if (APP_TYPES.includes(widget.type)) {
    const items: PickItem[] = [
      { id: 'master', label: 'Gesamtlautstärke' },
      ...(audio?.apps ?? []).map((a) => ({ id: a.id, label: a.name, sub: `${Math.round(a.volume * 100)}%` })),
    ];
    if (c.target && !items.some((o) => o.id === c.target))
      items.push({ id: c.target, label: c.target, sub: 'gerade still' });
    return (
      <Sheet title={title} onClose={onClose}>
        <Text style={styles.label}>Für welche App? (Nur Apps, die gerade Ton machen, stehen hier.)</Text>
        <PickList
          items={items}
          selected={c.target ?? 'master'}
          onPick={(i) => set({ target: i.id, label: i.label })}
          empty=""
        />
        <SaveRow onSave={() => onSave(c)} onClose={onClose} />
      </Sheet>
    );
  }

  if (widget.type === 'playlist') {
    const ready = spotify?.status === 'ready';
    return (
      <Sheet title={title} onClose={onClose}>
        {ready ? (
          <>
            <PickList
              searchable
              items={(spotify?.playlists ?? []).map((p) => ({
                id: p.uri,
                label: p.name,
                sub: p.owner,
                image: p.image,
              }))}
              selected={c.target}
              onPick={(i) => set({ target: i.id, label: i.label, image: i.image ?? undefined })}
              empty="Keine Playlists."
            />
            <View style={styles.chips}>
              <Chip label="Der Reihe nach" active={!c.shuffle} onPress={() => set({ shuffle: false })} />
              <Chip label="Zufällig" active={!!c.shuffle} onPress={() => set({ shuffle: true })} />
            </View>
          </>
        ) : (
          <Text style={styles.label}>Verbinde zuerst Spotify im Widget „Spotify-Playlists“ (Tab Musik).</Text>
        )}
        <SaveRow onSave={() => onSave(c)} onClose={onClose} />
      </Sheet>
    );
  }

  if (widget.type === 'appButton') {
    return (
      <Sheet title={title} onClose={onClose}>
        <PickList
          searchable
          items={launcher.map((l) => ({ id: l.id, label: l.name, sub: l.folder }))}
          selected={c.target}
          onPick={(i) => set({ target: i.id, label: i.label })}
          empty="Warte auf das Startmenü vom PC …"
        />
        <SaveRow onSave={() => onSave(c)} onClose={onClose} />
      </Sheet>
    );
  }

  if (widget.type === 'soundTile') {
    return (
      <Sheet title={title} onClose={onClose}>
        <PickList
          searchable
          items={(soundboard?.sounds ?? []).map((snd) => ({ id: snd.id, label: snd.name, sub: snd.folder }))}
          selected={c.target}
          onPick={(i) => set({ target: i.id, label: i.label })}
          empty={soundboard?.available ? 'Keine Sounds.' : 'Potato Clips läuft nicht.'}
        />
        <SaveRow onSave={() => onSave(c)} onClose={onClose} />
      </Sheet>
    );
  }

  if (widget.type === 'outputToggle') {
    const items: PickItem[] = (audio?.outputs ?? []).map((o) => ({ id: o.id, label: o.name }));
    return (
      <Sheet title={title} onClose={onClose}>
        <View style={styles.row}>
          <View style={{ flex: 1, gap: 8 }}>
            <Text style={styles.label}>Gerät 1</Text>
            <PickList
              items={items}
              selected={c.target}
              onPick={(i) => set({ target: i.id, label: i.label })}
              empty="Keine Geräte."
            />
          </View>
          <View style={{ flex: 1, gap: 8 }}>
            <Text style={styles.label}>Gerät 2</Text>
            <PickList
              items={items}
              selected={c.targetB}
              onPick={(i) => set({ targetB: i.id, labelB: i.label })}
              empty="Keine Geräte."
            />
          </View>
        </View>
        <SaveRow onSave={() => onSave(c)} onClose={onClose} />
      </Sheet>
    );
  }

  return (
    <Sheet title="Taste einstellen" onClose={onClose}>
      <ScrollView contentContainerStyle={{ gap: 14 }} keyboardShouldPersistTaps="handled">
        <View style={styles.row}>
          <Field
            label="Beschriftung"
            value={c.label ?? ''}
            onChange={(label) => set({ label })}
            placeholder="z. B. Discord stumm"
          />
          <Field label="Unterzeile" value={c.sub ?? ''} onChange={(sub) => set({ sub })} placeholder="optional" />
        </View>

        <Text style={styles.label}>Was soll passieren?</Text>
        <View style={styles.chips}>
          {KEY_ACTIONS.map((a) => (
            <Chip
              key={a.value}
              label={a.label}
              active={(c.action ?? '') === a.value}
              onPress={() => set({ action: a.value || undefined })}
            />
          ))}
        </View>

        {!c.action ? (
          <Field
            label="Tastenkombi (mit + verbinden)"
            value={c.combo ?? ''}
            onChange={(combo) => set({ combo: combo.trim().toLowerCase() })}
            placeholder="z. B. ctrl+shift+m, win+d, f13, alt+tab"
          />
        ) : null}

        <Text style={styles.label}>Symbol</Text>
        <View style={styles.icons}>
          {ICONS.map((icon) => (
            <Pressable
              key={icon}
              onPress={() => set({ icon })}
              accessibilityRole="button"
              accessibilityLabel={icon}
              accessibilityState={{ selected: c.icon === icon }}
              style={[styles.iconPick, c.icon === icon && { backgroundColor: colors.accent }]}
            >
              <Ionicons name={icon} size={22} color={c.icon === icon ? colors.bg : colors.text} />
            </Pressable>
          ))}
        </View>
      </ScrollView>
      <SaveRow onSave={() => onSave(c)} onClose={onClose} />
    </Sheet>
  );
}

function Field({
  label,
  value,
  onChange,
  placeholder,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
}) {
  return (
    <View style={{ flex: 1, gap: 6 }}>
      <Text style={styles.label}>{label}</Text>
      <TextInput
        value={value}
        onChangeText={onChange}
        placeholder={placeholder}
        placeholderTextColor={colors.textMute}
        autoCapitalize="none"
        autoCorrect={false}
        style={styles.input}
      />
    </View>
  );
}

function Chip({ label, active, onPress }: { label: string; active: boolean; onPress: () => void }) {
  return (
    <Pressable
      onPress={onPress}
      accessibilityRole="button"
      accessibilityState={{ selected: active }}
      style={[styles.chip, active && { backgroundColor: colors.accent }]}
    >
      <Text style={[styles.chipText, active && { color: colors.bg }]}>{label}</Text>
    </Pressable>
  );
}

function SaveRow({ onSave, onClose }: { onSave: () => void; onClose: () => void }) {
  return (
    <View style={styles.saveRow}>
      <Pressable
        onPress={onClose}
        accessibilityRole="button"
        style={[styles.button, { backgroundColor: colors.tileHigh }]}
      >
        <Text style={[styles.buttonText, { color: colors.text }]}>Abbrechen</Text>
      </Pressable>
      <Pressable onPress={onSave} accessibilityRole="button" style={styles.button}>
        <Text style={styles.buttonText}>Speichern</Text>
      </Pressable>
    </View>
  );
}

const styles = StyleSheet.create({
  backdrop: {
    flex: 1,
    backgroundColor: 'rgba(0,0,0,0.6)',
    alignItems: 'center',
    justifyContent: 'center',
    padding: 32,
  },
  sheet: {
    width: '100%',
    maxWidth: 720,
    maxHeight: '100%',
    backgroundColor: colors.tile,
    borderRadius: radius.tile,
    padding: 22,
    gap: 14,
  },
  sheetHead: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  sheetTitle: { color: colors.text, fontSize: 20, fontWeight: '700' },
  close: {
    width: 44,
    height: 44,
    borderRadius: 12,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
  },
  catalog: { flexDirection: 'row', flexWrap: 'wrap', gap: 10 },
  catalogItem: {
    width: '48.8%',
    minHeight: 72,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
    padding: 12,
    borderRadius: radius.button,
    backgroundColor: colors.tileHigh,
  },
  itemName: { color: colors.text, fontSize: 15, fontWeight: '600' },
  itemDesc: { color: colors.textMute, fontSize: 12 },
  itemSize: { color: colors.textDim, fontSize: 12 },
  row: { flexDirection: 'row', gap: 12 },
  label: { color: colors.textDim, fontSize: 13 },
  input: {
    height: 48,
    borderRadius: radius.button,
    borderWidth: 1,
    borderColor: colors.line,
    backgroundColor: colors.bg,
    color: colors.text,
    paddingHorizontal: 12,
    fontSize: 16,
  },
  chips: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  chip: {
    minHeight: 40,
    paddingHorizontal: 14,
    borderRadius: 20,
    backgroundColor: colors.tileHigh,
    justifyContent: 'center',
  },
  chipText: { color: colors.text, fontSize: 13, fontWeight: '600' },
  icons: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  iconPick: {
    width: 48,
    height: 48,
    borderRadius: 12,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
  },
  pickGrid: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  pickItem: {
    width: '49%',
    minHeight: 52,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 10,
    paddingHorizontal: 10,
    paddingVertical: 6,
    borderRadius: radius.button,
    backgroundColor: colors.tileHigh,
  },
  pickImage: { width: 40, height: 40, borderRadius: 8 },
  pickLabel: { color: colors.text, fontSize: 14, fontWeight: '600' },
  pickSub: { color: colors.textMute, fontSize: 12 },
  saveRow: { flexDirection: 'row', justifyContent: 'flex-end', gap: 10 },
  button: {
    height: 48,
    paddingHorizontal: 22,
    borderRadius: radius.button,
    backgroundColor: colors.accent,
    justifyContent: 'center',
  },
  buttonText: { color: colors.bg, fontSize: 15, fontWeight: '700' },
});
