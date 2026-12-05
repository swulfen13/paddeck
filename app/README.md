# PadDeck app (iPad, Expo)

The iPad side of PadDeck. See the [main README](../README.md) for the full setup.

```bash
npm install
npx expo start   # scan the QR code with the iPad camera → opens in Expo Go
```

## Structure

| File | What it does |
|---|---|
| `App.tsx` | Connect screen or deck |
| `src/ConnectScreen.tsx` | IP, port and code (saved on the device) |
| `src/DeckScreen.tsx` | Header, tabs, edit mode, add/configure sheets |
| `src/Grid.tsx` | 8×6 grid: draws widgets, drag to move, handle to resize |
| `src/layout.ts` | Layout model, default tabs, saving |
| `src/useCompanion.ts` | WebSocket to the companion, auto-reconnect |
| `src/protocol.ts` | Message types (see `docs/PROTOCOL.md`) |
| `src/lyrics.ts` | Lyrics from LRCLIB (LRC + word timing) |
| `src/widgets/` | All widgets; `specs.ts` lists them (name, size), `registry.tsx` maps them to components |

## Adding a widget

1. Write a component that takes `WidgetProps` (`widget`, `width`, `height`) and reads data with `useDeck()`.
2. Add its type to `WidgetType` in `src/layout.ts`.
3. Describe it in `src/widgets/specs.ts` and map it in `src/widgets/registry.tsx`.
4. If it needs settings, add a case to `ConfigSheet` in `src/EditSheets.tsx`.

Checks: `npx tsc --noEmit` and `npx expo lint`.
