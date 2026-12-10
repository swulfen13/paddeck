import { StatusBar } from 'expo-status-bar';
import { useCallback, useEffect, useState } from 'react';
import { ActivityIndicator, Platform, StyleSheet, View } from 'react-native';

import { ConnectScreen } from './src/ConnectScreen';
import { DeckScreen } from './src/DeckScreen';
import { DialogProvider } from './src/dialog';
import { PcScreen } from './src/PcScreen';
import { ConnectionSettings, clearSettings, loadSettings, saveSettings } from './src/settings';
import { colors } from './src/theme';

/** http://localhost:39871/pc = PC-Dashboard statt Deck */
const IS_PC_PAGE = Platform.OS === 'web' && typeof window !== 'undefined' && /^\/pc\/?$/.test(window.location.pathname);

export default function App() {
  if (IS_PC_PAGE) {
    return (
      <DialogProvider>
        <View style={styles.root}>
          <PcScreen />
        </View>
      </DialogProvider>
    );
  }
  return <DeckApp />;
}

function DeckApp() {
  const [loaded, setLoaded] = useState(false);
  const [saved, setSaved] = useState<ConnectionSettings | null>(null);
  const [active, setActive] = useState<ConnectionSettings | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Gespeicherte Verbindung laden und direkt verbinden.
  useEffect(() => {
    loadSettings().then((s) => {
      setSaved(s);
      setActive(s);
      setLoaded(true);
    });
  }, []);

  const connect = useCallback((s: ConnectionSettings) => {
    setError(null);
    setSaved(s);
    setActive(s);
    saveSettings(s);
  }, []);

  const leave = useCallback((reason?: string) => {
    setActive(null);
    if (reason) {
      setError(reason);
      clearSettings(); // falscher Code: nicht beim nächsten Start wieder probieren
    }
  }, []);

  return (
    <DialogProvider>
      <View style={styles.root}>
        <StatusBar style="light" hidden />
        {!loaded ? (
          <ActivityIndicator color={colors.accent} style={{ flex: 1 }} />
        ) : active ? (
          <DeckScreen settings={active} onLeave={leave} />
        ) : (
          <ConnectScreen initial={saved} error={error} onConnect={connect} />
        )}
      </View>
    </DialogProvider>
  );
}

const styles = StyleSheet.create({
  root: { flex: 1, backgroundColor: colors.bg },
});
