import Ionicons from '@expo/vector-icons/Ionicons';
import { createElement, useState } from 'react';
import { Pressable, StyleSheet, Switch, Text, TextInput, View } from 'react-native';

import { AssistantSettings, AssistantSettingsPatch, Command } from './protocol';
import { colors, radius } from './theme';
import { pressedStyle } from './ui';

const LOOK_NAMES: Record<string, string> = { blob: 'Blob', robo: 'Robo', kitty: 'Kitty', orb: 'Orb' };
const SWATCHES = ['#b8f26b', '#6bc7f2', '#f2a86b', '#c49bff', '#ff7aa8', '#f2e16b'];
const PROVIDERS: { id: AssistantSettings['provider']; label: string; sub: string }[] = [
  { id: 'ollama', label: 'Lokal', sub: 'Ollama' },
  { id: 'openai', label: 'OpenAI-kompatibel', sub: 'OpenAI, Groq, OpenRouter, LM Studio' },
  { id: 'anthropic', label: 'Anthropic', sub: 'Claude' },
];
/** Bekannte OpenAI-kompatible Adressen */
const OPENAI_PRESETS = [
  { label: 'OpenAI', url: 'https://api.openai.com/v1' },
  { label: 'Groq', url: 'https://api.groq.com/openai/v1' },
  { label: 'OpenRouter', url: 'https://openrouter.ai/api/v1' },
  { label: 'LM Studio', url: 'http://localhost:1234/v1' },
];

/** Live-Vorschau der Figur (dieselbe Seite wie das Fenster auf der Taskleiste) */
function Preview({ look, color, size }: { look: string; color: string; size: number }) {
  const src = `buddy.html?preview=1&look=${encodeURIComponent(look)}&color=${encodeURIComponent(color)}`;
  return createElement('iframe', {
    src,
    title: LOOK_NAMES[look] ?? look,
    tabIndex: -1,
    style: { width: size, height: size, border: 0, background: 'transparent', pointerEvents: 'none' },
  });
}

/** Einstellungen des Assistenten im PC-Dashboard: Figur, Name, Anbieter. */
export function AssistantSettingsCard({
  settings,
  send,
}: {
  settings: AssistantSettings;
  send: (cmd: Command) => boolean;
}) {
  const save = (patch: AssistantSettingsPatch) => send({ action: 'assistant.settings', settings: patch });
  const [name, setName] = useState(settings.name);
  const [model, setModel] = useState(settings.model);
  const [baseUrl, setBaseUrl] = useState(settings.baseUrl);
  const [key, setKey] = useState('');

  const cloud = settings.provider !== 'ollama';
  const looks = settings.looks?.length ? settings.looks : Object.keys(LOOK_NAMES);

  return (
    <View style={styles.card} nativeID="assistant">
      <View style={styles.head}>
        <Preview look={settings.look} color={settings.color} size={84} />
        <View style={{ flex: 1, gap: 4 }}>
          <Text style={styles.title}>{settings.name}</Text>
          <Text style={styles.dim}>
            Dein Assistent. Sitzt auf der Taskleiste – gedrückt halten zum Sprechen, Rechtsklick öffnet diese
            Einstellungen.
          </Text>
        </View>
      </View>

      <Text style={styles.label}>Aussehen</Text>
      <View style={styles.row}>
        {looks.map((l) => (
          <Pressable
            key={l}
            onPress={() => save({ look: l })}
            accessibilityRole="radio"
            accessibilityState={{ selected: settings.look === l }}
            accessibilityLabel={LOOK_NAMES[l] ?? l}
            style={({ pressed }) => [styles.look, settings.look === l && styles.lookOn, pressed && pressedStyle]}
          >
            <Preview look={l} color={settings.color} size={56} />
            <Text style={styles.lookName}>{LOOK_NAMES[l] ?? l}</Text>
          </Pressable>
        ))}
      </View>
      <View style={styles.row}>
        {SWATCHES.map((c) => (
          <Pressable
            key={c}
            onPress={() => save({ color: c })}
            accessibilityRole="radio"
            accessibilityState={{ selected: settings.color === c }}
            accessibilityLabel={`Farbe ${c}`}
            style={[styles.swatch, { backgroundColor: c }, settings.color === c && styles.swatchOn]}
          />
        ))}
      </View>

      <Text style={styles.label}>Name und Aktivierung</Text>
      <View style={styles.inputRow}>
        <TextInput
          value={name}
          onChangeText={setName}
          onBlur={() => name.trim() && name !== settings.name && save({ name })}
          onSubmitEditing={() => name.trim() && save({ name })}
          maxLength={20}
          placeholder="Name"
          placeholderTextColor={colors.textMute}
          style={styles.input}
          accessibilityLabel="Name des Assistenten"
        />
      </View>
      <Text style={styles.small}>
        Sag „Hey {settings.name}, …“ vor einem Befehl – oder halt einfach Strg+Alt+Leertaste bzw. die Figur gedrückt.
      </Text>
      <Toggle
        label={`Auf „${settings.name}“ hören`}
        sub="Experimentell: das PC-Mikro bleibt an und jeder Satz wird lokal geprüft – braucht etwas CPU, während du redest."
        value={settings.wake}
        onChange={(v) => save({ wake: v })}
      />
      <Toggle label="Figur auf der Taskleiste" value={settings.buddy} onChange={(v) => save({ buddy: v })} />
      {settings.buddy ? (
        <Segmented
          options={[
            { id: 'left', label: 'Links' },
            { id: 'center', label: 'Mitte' },
            { id: 'right', label: 'Rechts' },
          ]}
          value={settings.position}
          onChange={(p) => save({ position: p as AssistantSettings['position'] })}
        />
      ) : null}

      <Text style={styles.label}>Wer denkt mit?</Text>
      <View style={{ gap: 8 }}>
        {PROVIDERS.map((p) => (
          <Pressable
            key={p.id}
            onPress={() => save({ provider: p.id })}
            accessibilityRole="radio"
            accessibilityState={{ selected: settings.provider === p.id }}
            style={({ pressed }) => [styles.provider, settings.provider === p.id && styles.providerOn, pressed && pressedStyle]}
          >
            <Ionicons
              name={settings.provider === p.id ? 'radio-button-on' : 'radio-button-off'}
              size={18}
              color={settings.provider === p.id ? colors.accent : colors.textMute}
            />
            <View style={{ flex: 1 }}>
              <Text style={styles.providerLabel}>{p.label}</Text>
              <Text style={styles.small}>{p.sub}</Text>
            </View>
          </Pressable>
        ))}
      </View>

      {settings.provider === 'openai' ? (
        <View style={styles.row}>
          {OPENAI_PRESETS.map((p) => (
            <Pressable
              key={p.label}
              onPress={() => save({ baseUrl: p.url })}
              style={({ pressed }) => [
                styles.chip,
                (settings.baseUrl || settings.defaultBaseUrl) === p.url && styles.chipOn,
                pressed && pressedStyle,
              ]}
            >
              <Text style={styles.chipText}>{p.label}</Text>
            </Pressable>
          ))}
        </View>
      ) : null}

      <View style={{ gap: 8 }}>
        <TextInput
          value={model}
          onChangeText={setModel}
          onBlur={() => model !== settings.model && save({ model })}
          onSubmitEditing={() => save({ model })}
          placeholder={`Modell (Standard: ${settings.defaultModel})`}
          placeholderTextColor={colors.textMute}
          style={styles.input}
          autoCapitalize="none"
          accessibilityLabel="Modell"
        />
        {settings.provider !== 'anthropic' ? (
          <TextInput
            value={baseUrl}
            onChangeText={setBaseUrl}
            onBlur={() => baseUrl !== settings.baseUrl && save({ baseUrl })}
            onSubmitEditing={() => save({ baseUrl })}
            placeholder={`Adresse (Standard: ${settings.defaultBaseUrl})`}
            placeholderTextColor={colors.textMute}
            style={styles.input}
            autoCapitalize="none"
            accessibilityLabel="Adresse"
          />
        ) : null}
        {cloud ? (
          <View style={styles.inputRow}>
            <TextInput
              value={key}
              onChangeText={setKey}
              secureTextEntry
              placeholder={settings.hasKey ? 'API-Schlüssel gespeichert ✓ (neuer ersetzt ihn)' : 'API-Schlüssel'}
              placeholderTextColor={colors.textMute}
              style={[styles.input, { flex: 1, minWidth: 0 }]}
              autoCapitalize="none"
              accessibilityLabel="API-Schlüssel"
            />
            <Pressable
              onPress={() => {
                if (key.trim()) save({ apiKey: key.trim() });
                setKey('');
              }}
              style={({ pressed }) => [styles.btn, pressed && pressedStyle]}
            >
              <Text style={styles.btnText}>Speichern</Text>
            </Pressable>
            {settings.hasKey ? (
              <Pressable
                onPress={() => save({ apiKey: '-' })}
                accessibilityLabel="API-Schlüssel löschen"
                style={({ pressed }) => [styles.btnGhost, pressed && pressedStyle]}
              >
                <Ionicons name="trash-outline" size={18} color={colors.textDim} />
              </Pressable>
            ) : null}
          </View>
        ) : null}
        <Text style={styles.small}>
          {cloud
            ? 'Die Spracherkennung bleibt lokal. Nur Sätze, die kein fester Befehl versteht, gehen mit App-, Playlist- und Songnamen an den Anbieter. Der Schlüssel bleibt verschlüsselt auf diesem PC.'
            : 'Alles bleibt auf deinem PC. Ollama installieren (ollama.com), dann im Terminal: ollama pull ' +
              settings.defaultModel}
        </Text>
      </View>
    </View>
  );
}

function Toggle({
  label,
  sub,
  value,
  onChange,
}: {
  label: string;
  sub?: string;
  value: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <View style={styles.toggle}>
      <View style={{ flex: 1, gap: 2 }}>
        <Text style={styles.providerLabel}>{label}</Text>
        {sub ? <Text style={styles.small}>{sub}</Text> : null}
      </View>
      <Switch
        value={value}
        onValueChange={onChange}
        trackColor={{ true: colors.accent, false: colors.tileHigh }}
        thumbColor={colors.text}
        accessibilityLabel={label}
      />
    </View>
  );
}

function Segmented({
  options,
  value,
  onChange,
}: {
  options: { id: string; label: string }[];
  value: string;
  onChange: (id: string) => void;
}) {
  return (
    <View style={styles.segmented} accessibilityRole="radiogroup">
      {options.map((o) => (
        <Pressable
          key={o.id}
          onPress={() => onChange(o.id)}
          accessibilityRole="radio"
          accessibilityState={{ selected: value === o.id }}
          style={[styles.segment, value === o.id && styles.segmentOn]}
        >
          <Text style={[styles.chipText, value === o.id && { color: colors.bg }]}>{o.label}</Text>
        </Pressable>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  card: { backgroundColor: colors.tile, borderRadius: radius.tile, padding: 22, gap: 12, flexGrow: 1, flexBasis: 380 },
  head: { flexDirection: 'row', alignItems: 'center', gap: 14 },
  title: { color: colors.text, fontSize: 20, fontWeight: '700' },
  label: { color: colors.text, fontSize: 15, fontWeight: '600', marginTop: 6 },
  dim: { color: colors.textDim, fontSize: 14, lineHeight: 20 },
  small: { color: colors.textMute, fontSize: 12, lineHeight: 17 },
  row: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  look: {
    alignItems: 'center',
    paddingTop: 6,
    paddingBottom: 8,
    paddingHorizontal: 6,
    borderRadius: 14,
    borderWidth: 1,
    borderColor: colors.line,
    width: 74,
  },
  lookOn: { borderColor: colors.accent, backgroundColor: colors.tileHigh },
  lookName: { color: colors.textDim, fontSize: 12 },
  swatch: { width: 30, height: 30, borderRadius: 15, borderWidth: 2, borderColor: 'transparent' },
  swatchOn: { borderColor: colors.text, transform: [{ scale: 1.1 }] },
  inputRow: { flexDirection: 'row', gap: 8, alignItems: 'center' },
  input: {
    flex: 1,
    backgroundColor: colors.bg,
    color: colors.text,
    borderRadius: radius.button,
    paddingHorizontal: 14,
    paddingVertical: 11,
    fontSize: 15,
    borderWidth: 1,
    borderColor: colors.line,
  },
  toggle: { flexDirection: 'row', alignItems: 'center', gap: 12, paddingVertical: 4 },
  segmented: { flexDirection: 'row', backgroundColor: colors.bg, borderRadius: 999, padding: 3, alignSelf: 'flex-start' },
  segment: { paddingHorizontal: 14, paddingVertical: 7, borderRadius: 999 },
  segmentOn: { backgroundColor: colors.accent },
  provider: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 10,
    padding: 12,
    borderRadius: radius.button,
    borderWidth: 1,
    borderColor: colors.line,
  },
  providerOn: { borderColor: colors.accent, backgroundColor: colors.tileHigh },
  providerLabel: { color: colors.text, fontSize: 14, fontWeight: '600' },
  chip: { borderWidth: 1, borderColor: colors.line, borderRadius: 999, paddingHorizontal: 12, paddingVertical: 6 },
  chipOn: { borderColor: colors.accent },
  chipText: { color: colors.textDim, fontSize: 13 },
  btn: { backgroundColor: colors.accent, borderRadius: radius.button, paddingHorizontal: 14, paddingVertical: 11 },
  btnText: { color: colors.bg, fontWeight: '700', fontSize: 14 },
  btnGhost: { padding: 10, borderRadius: radius.button, backgroundColor: colors.tileHigh },
});
