import { useState } from 'react';
import { Pressable, StyleSheet, Text, TextInput, View } from 'react-native';

import { ConnectionSettings, DEFAULT_PORT } from './settings';
import { colors, radius } from './theme';

type Props = {
  initial: ConnectionSettings | null;
  error?: string | null;
  onConnect: (s: ConnectionSettings) => void;
};

export function ConnectScreen({ initial, error, onConnect }: Props) {
  const [host, setHost] = useState(initial?.host ?? '');
  const [port, setPort] = useState(String(initial?.port ?? DEFAULT_PORT));
  const [token, setToken] = useState(initial?.token ?? '');

  const valid = host.trim().length > 0 && /^\d{6}$/.test(token.trim()) && Number(port) > 0;

  return (
    <View style={styles.root}>
      <View style={styles.card}>
        <Text style={styles.title}>PadDeck verbinden</Text>
        <Text style={styles.hint}>Starte die Companion-App auf dem PC. Dort stehen IP, Port und Code.</Text>

        <View style={styles.row}>
          <Field label="IP-Adresse" style={{ flex: 3 }}>
            <TextInput
              value={host}
              onChangeText={setHost}
              placeholder="192.168.0.42"
              placeholderTextColor={colors.textMute}
              keyboardType="numbers-and-punctuation"
              autoCapitalize="none"
              autoCorrect={false}
              style={styles.input}
            />
          </Field>
          <Field label="Port" style={{ flex: 1 }}>
            <TextInput value={port} onChangeText={setPort} keyboardType="number-pad" style={styles.input} />
          </Field>
        </View>

        <Field label="Code (6 Ziffern)">
          <TextInput
            value={token}
            onChangeText={setToken}
            placeholder="123456"
            placeholderTextColor={colors.textMute}
            keyboardType="number-pad"
            maxLength={6}
            style={[styles.input, styles.code]}
          />
        </Field>

        {error ? <Text style={styles.error}>{error}</Text> : null}

        <Pressable
          disabled={!valid}
          onPress={() => onConnect({ host: host.trim(), port: Number(port), token: token.trim() })}
          style={({ pressed }) => [
            styles.button,
            !valid && { opacity: 0.4 },
            pressed && { transform: [{ scale: 0.98 }] },
          ]}
        >
          <Text style={styles.buttonText}>Verbinden</Text>
        </Pressable>
      </View>
    </View>
  );
}

function Field({ label, style, children }: { label: string; style?: object; children: React.ReactNode }) {
  return (
    <View style={[{ gap: 6 }, style]}>
      <Text style={styles.label}>{label}</Text>
      {children}
    </View>
  );
}

const styles = StyleSheet.create({
  root: { flex: 1, alignItems: 'center', justifyContent: 'center', padding: 24 },
  card: {
    width: '100%',
    maxWidth: 520,
    backgroundColor: colors.tile,
    borderRadius: radius.tile,
    padding: 28,
    gap: 18,
  },
  title: { color: colors.text, fontSize: 26, fontWeight: '700' },
  hint: { color: colors.textDim, fontSize: 15, lineHeight: 21 },
  row: { flexDirection: 'row', gap: 12 },
  label: { color: colors.textDim, fontSize: 13 },
  input: {
    height: 52,
    borderRadius: radius.button,
    borderWidth: 1,
    borderColor: colors.line,
    backgroundColor: colors.bg,
    color: colors.text,
    paddingHorizontal: 14,
    fontSize: 18,
  },
  code: { letterSpacing: 6, fontSize: 24, fontWeight: '600' },
  error: { color: colors.warn, fontSize: 15 },
  button: {
    height: 56,
    borderRadius: radius.button,
    backgroundColor: colors.accent,
    alignItems: 'center',
    justifyContent: 'center',
  },
  buttonText: { color: colors.bg, fontSize: 17, fontWeight: '700' },
});
