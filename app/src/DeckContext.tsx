import { createContext, useContext } from 'react';

import { Command } from './protocol';
import { useCompanion } from './useCompanion';

export type DeckData = ReturnType<typeof useCompanion> & {
  /** Befehl schicken mit Haptik-Feedback (für Knöpfe) */
  press: (cmd: Command) => void;
};

export const DeckContext = createContext<DeckData | null>(null);

/** Zugriff auf PC-Status und Befehle aus jedem Widget. */
export function useDeck(): DeckData {
  const ctx = useContext(DeckContext);
  if (!ctx) throw new Error('useDeck außerhalb von DeckContext');
  return ctx;
}
