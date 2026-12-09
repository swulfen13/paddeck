import { ReactNode, createContext, useCallback, useContext, useMemo, useState } from 'react';
import { Modal, Pressable, StyleSheet, Text, TextInput, View } from 'react-native';

import { colors, radius } from './theme';

/**
 * Eigene Dialoge statt `Alert.alert` / `Alert.prompt`: Die gibt es im Browser nicht
 * (react-native-web zeigt dort nichts an). So sehen Rückfragen überall gleich aus.
 */

export type DialogButton = { text: string; style?: 'default' | 'cancel' | 'destructive'; onPress?: () => void };

type Dialog = {
  title: string;
  message?: string;
  buttons: DialogButton[];
  input?: { value: string; onSubmit: (text: string) => void };
};

type DialogApi = {
  /** Wie `Alert.alert`: Titel, Text, Knöpfe (ohne Knöpfe: nur "OK"). */
  alert: (title: string, message?: string, buttons?: DialogButton[]) => void;
  /** Texteingabe, z. B. zum Umbenennen. */
  prompt: (title: string, initial: string, onSubmit: (text: string) => void) => void;
};

const DialogContext = createContext<DialogApi | null>(null);

export function useDialog(): DialogApi {
  const ctx = useContext(DialogContext);
  if (!ctx) throw new Error('useDialog außerhalb von DialogProvider');
  return ctx;
}

export function DialogProvider({ children }: { children: ReactNode }) {
  const [dialog, setDialog] = useState<Dialog | null>(null);
  const [text, setText] = useState('');

  const alert = useCallback((title: string, message?: string, buttons?: DialogButton[]) => {
    setDialog({ title, message, buttons: buttons?.length ? buttons : [{ text: 'OK' }] });
  }, []);

  const prompt = useCallback((title: string, initial: string, onSubmit: (t: string) => void) => {
    setText(initial);
    setDialog({
      title,
      buttons: [{ text: 'Abbrechen', style: 'cancel' }, { text: 'Speichern' }],
      input: { value: initial, onSubmit },
    });
  }, []);

  const api = useMemo(() => ({ alert, prompt }), [alert, prompt]);

  const press = (b: DialogButton) => {
    const d = dialog;
    setDialog(null);
    if (d?.input && b.style !== 'cancel') d.input.onSubmit(text);
    b.onPress?.();
  };

  const cancel = () => {
    const b = dialog?.buttons.find((x) => x.style === 'cancel');
    setDialog(null);
    b?.onPress?.();
  };

  // Viele Knöpfe (z. B. Tab-Menü) untereinander, sonst nebeneinander
  const stacked = (dialog?.buttons.length ?? 0) > 2;

  return (
    <DialogContext.Provider value={api}>
      {children}
      <Modal
        visible={!!dialog}
        transparent
        animationType="fade"
        supportedOrientations={['landscape', 'portrait']}
        onRequestClose={cancel}
      >
        <Pressable style={styles.backdrop} onPress={cancel} accessibilityLabel="Schließen">
          <Pressable style={styles.box} onPress={() => {}} accessibilityRole="alert">
            <Text style={styles.title}>{dialog?.title}</Text>
            {dialog?.message ? <Text style={styles.message}>{dialog.message}</Text> : null}
            {dialog?.input ? (
              <TextInput
                value={text}
                onChangeText={setText}
                autoFocus
                selectTextOnFocus
                onSubmitEditing={() => press({ text: 'Speichern' })}
                style={styles.input}
              />
            ) : null}
            <View style={[styles.buttons, stacked && styles.buttonsStacked]}>
              {dialog?.buttons.map((b) => (
                <Pressable
                  key={b.text}
                  onPress={() => press(b)}
                  accessibilityRole="button"
                  style={({ pressed }) => [
                    styles.button,
                    !stacked && { flex: 1 },
                    b.style === 'cancel' && styles.cancel,
                    b.style === 'destructive' && styles.destructive,
                    pressed && { opacity: 0.8 },
                  ]}
                >
                  <Text
                    style={[
                      styles.buttonText,
                      b.style === 'cancel' && { color: colors.text },
                      b.style === 'destructive' && { color: colors.bg },
                    ]}
                  >
                    {b.text}
                  </Text>
                </Pressable>
              ))}
            </View>
          </Pressable>
        </Pressable>
      </Modal>
    </DialogContext.Provider>
  );
}

const styles = StyleSheet.create({
  backdrop: {
    flex: 1,
    backgroundColor: 'rgba(0,0,0,0.6)',
    alignItems: 'center',
    justifyContent: 'center',
    padding: 24,
  },
  box: { width: '100%', maxWidth: 420, backgroundColor: colors.tile, borderRadius: radius.tile, padding: 22, gap: 12 },
  title: { color: colors.text, fontSize: 18, fontWeight: '700' },
  message: { color: colors.textDim, fontSize: 15, lineHeight: 21 },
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
  buttons: { flexDirection: 'row', gap: 10, marginTop: 6 },
  buttonsStacked: { flexDirection: 'column' },
  button: {
    minHeight: 48,
    paddingHorizontal: 16,
    borderRadius: radius.button,
    backgroundColor: colors.accent,
    alignItems: 'center',
    justifyContent: 'center',
  },
  cancel: { backgroundColor: colors.tileHigh },
  destructive: { backgroundColor: colors.warn },
  buttonText: { color: colors.bg, fontSize: 15, fontWeight: '700' },
});
