import Ionicons from '@expo/vector-icons/Ionicons';
import * as Haptics from 'expo-haptics';
import { useEffect, useRef, useState } from 'react';
import { PanResponder, PanResponderInstance, Pressable, StyleSheet, Text, View } from 'react-native';

import { COLS, ROWS, Rect, Tab, Widget, fits } from './layout';
import { colors } from './theme';
import { WIDGETS } from './widgets/registry';

const GAP = 12;

type Cell = { w: number; h: number };

type Props = {
  tab: Tab;
  editing: boolean;
  onMove: (id: string, rect: Rect) => void;
  onDelete: (id: string) => void;
  onConfigure: (widget: Widget) => void;
};

/** Zeichnet die Widgets eines Tabs ins 8×6-Raster; im Bearbeiten-Modus verschieb- und skalierbar. */
export function Grid({ tab, editing, onMove, onDelete, onConfigure }: Props) {
  const [size, setSize] = useState({ w: 0, h: 0 });
  const cell: Cell = {
    w: (size.w - GAP * (COLS - 1)) / COLS,
    h: (size.h - GAP * (ROWS - 1)) / ROWS,
  };

  return (
    <View
      style={styles.grid}
      onLayout={(e) => setSize({ w: e.nativeEvent.layout.width, h: e.nativeEvent.layout.height })}
    >
      {editing && size.w > 0 ? <Guides cell={cell} /> : null}
      {size.w > 0
        ? tab.widgets.map((w) => (
            <WidgetFrame
              key={w.id}
              widget={w}
              cell={cell}
              editing={editing}
              canPlace={(r) => fits(tab, r, w.id)}
              onCommit={(r) => onMove(w.id, r)}
              onDelete={() => onDelete(w.id)}
              onConfigure={() => onConfigure(w)}
            />
          ))
        : null}
    </View>
  );
}

const toPx = (r: Rect, cell: Cell) => ({
  left: r.x * (cell.w + GAP),
  top: r.y * (cell.h + GAP),
  width: r.w * cell.w + (r.w - 1) * GAP,
  height: r.h * cell.h + (r.h - 1) * GAP,
});

function Guides({ cell }: { cell: Cell }) {
  const cells = [];
  for (let y = 0; y < ROWS; y++) {
    for (let x = 0; x < COLS; x++) {
      cells.push(<View key={`${x}-${y}`} style={[styles.guide, toPx({ x, y, w: 1, h: 1 }, cell)]} />);
    }
  }
  return <>{cells}</>;
}

type Drag = { kind: 'move' | 'resize'; dx: number; dy: number };

/** Werte, die die Gesten-Handler brauchen, ohne neu erzeugt zu werden. */
type Live = { widget: Widget; cell: Cell; canPlace: (r: Rect) => boolean; onCommit: (r: Rect) => void };

function target(live: Live, drag: Drag): Rect {
  const { widget: w, cell } = live;
  const stepX = cell.w + GAP;
  const stepY = cell.h + GAP;
  const [minW, minH] = WIDGETS[w.type].min;
  if (drag.kind === 'move') {
    return {
      x: Math.min(COLS - w.w, Math.max(0, Math.round(w.x + drag.dx / stepX))),
      y: Math.min(ROWS - w.h, Math.max(0, Math.round(w.y + drag.dy / stepY))),
      w: w.w,
      h: w.h,
    };
  }
  return {
    x: w.x,
    y: w.y,
    w: Math.min(COLS - w.x, Math.max(minW, Math.round(w.w + drag.dx / stepX))),
    h: Math.min(ROWS - w.y, Math.max(minH, Math.round(w.h + drag.dy / stepY))),
  };
}

function makeResponder(
  live: { current: Live },
  kind: Drag['kind'],
  setDrag: (d: Drag | null) => void,
): PanResponderInstance {
  let last: Drag = { kind, dx: 0, dy: 0 };
  return PanResponder.create({
    onStartShouldSetPanResponder: () => true,
    onMoveShouldSetPanResponder: () => true,
    onPanResponderTerminationRequest: () => false,
    onPanResponderGrant: () => {
      last = { kind, dx: 0, dy: 0 };
      setDrag(last);
      Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Light);
    },
    onPanResponderMove: (_, g) => {
      last = { kind, dx: g.dx, dy: g.dy };
      setDrag(last);
    },
    onPanResponderRelease: () => {
      const r = target(live.current, last);
      const w = live.current.widget;
      const changed = r.x !== w.x || r.y !== w.y || r.w !== w.w || r.h !== w.h;
      if (changed && live.current.canPlace(r)) {
        live.current.onCommit(r);
        Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success);
      } else if (changed) {
        Haptics.notificationAsync(Haptics.NotificationFeedbackType.Warning);
      }
      setDrag(null);
    },
    onPanResponderTerminate: () => setDrag(null),
  });
}

function WidgetFrame({
  widget,
  cell,
  editing,
  canPlace,
  onCommit,
  onDelete,
  onConfigure,
}: {
  widget: Widget;
  cell: Cell;
  editing: boolean;
  canPlace: (r: Rect) => boolean;
  onCommit: (r: Rect) => void;
  onDelete: () => void;
  onConfigure: () => void;
}) {
  const spec = WIDGETS[widget.type];
  const [drag, setDrag] = useState<Drag | null>(null);
  const live = useRef<Live>({ widget, cell, canPlace, onCommit });
  useEffect(() => {
    live.current = { widget, cell, canPlace, onCommit };
  });
  // Die Handler lesen die Ref erst bei Gesten, nicht beim Rendern (übliches PanResponder-Muster).
  // eslint-disable-next-line react-hooks/refs
  const [move] = useState(() => makeResponder(live, 'move', setDrag));
  // eslint-disable-next-line react-hooks/refs
  const [resize] = useState(() => makeResponder(live, 'resize', setDrag));

  const base = toPx(widget, cell);
  const frame =
    drag?.kind === 'move'
      ? { ...base, left: base.left + drag.dx, top: base.top + drag.dy }
      : drag?.kind === 'resize'
        ? { ...base, width: Math.max(cell.w, base.width + drag.dx), height: Math.max(cell.h, base.height + drag.dy) }
        : base;
  const preview = drag ? target({ widget, cell, canPlace, onCommit }, drag) : null;
  const previewOk = preview ? canPlace(preview) : true;
  const { Component } = spec;

  return (
    <>
      {preview ? (
        <View
          pointerEvents="none"
          style={[styles.preview, toPx(preview, cell), { borderColor: previewOk ? colors.accent : colors.warn }]}
        />
      ) : null}
      <View style={[styles.frame, frame, drag && styles.dragging]}>
        <View style={StyleSheet.absoluteFill} pointerEvents={editing ? 'none' : 'auto'}>
          <Component widget={widget} width={frame.width} height={frame.height} />
        </View>
        {editing ? (
          <View style={[StyleSheet.absoluteFill, styles.editOverlay]} {...move.panHandlers}>
            {frame.width > 170 ? (
              <View style={styles.editLabel}>
                <Ionicons name="move" size={14} color={colors.bg} />
                <Text style={styles.editLabelText} numberOfLines={1}>
                  {spec.name}
                </Text>
              </View>
            ) : null}
            <View style={styles.editButtons}>
              {spec.configurable ? (
                <Pressable
                  onPress={onConfigure}
                  accessibilityRole="button"
                  accessibilityLabel={`${spec.name} einstellen`}
                  style={styles.editButton}
                >
                  <Ionicons name="settings-outline" size={20} color={colors.text} />
                </Pressable>
              ) : null}
              <Pressable
                onPress={onDelete}
                accessibilityRole="button"
                accessibilityLabel={`${spec.name} entfernen`}
                style={[styles.editButton, { backgroundColor: colors.warn }]}
              >
                <Ionicons name="close" size={20} color={colors.bg} />
              </Pressable>
            </View>
            <View style={styles.resize} {...resize.panHandlers} accessibilityLabel="Größe ändern">
              <Ionicons name="resize" size={18} color={colors.bg} />
            </View>
          </View>
        ) : null}
      </View>
    </>
  );
}

const styles = StyleSheet.create({
  grid: { flex: 1 },
  guide: {
    position: 'absolute',
    borderRadius: 14,
    borderWidth: 1,
    borderColor: 'rgba(255,255,255,0.06)',
    borderStyle: 'dashed',
  },
  frame: { position: 'absolute' },
  dragging: { zIndex: 10, opacity: 0.85 },
  preview: { position: 'absolute', borderRadius: 22, borderWidth: 2, borderStyle: 'dashed' },
  editOverlay: {
    borderRadius: 22,
    borderWidth: 2,
    borderColor: 'rgba(184,242,107,0.6)',
    backgroundColor: 'rgba(14,15,18,0.35)',
  },
  editLabel: {
    position: 'absolute',
    left: 8,
    top: 8,
    maxWidth: '60%',
    flexDirection: 'row',
    alignItems: 'center',
    gap: 4,
    paddingHorizontal: 8,
    paddingVertical: 4,
    borderRadius: 8,
    backgroundColor: colors.accent,
  },
  editLabelText: { color: colors.bg, fontSize: 12, fontWeight: '700' },
  editButtons: { position: 'absolute', right: 6, top: 6, flexDirection: 'row', gap: 6 },
  editButton: {
    width: 40,
    height: 40,
    borderRadius: 12,
    backgroundColor: colors.tileHigh,
    alignItems: 'center',
    justifyContent: 'center',
  },
  resize: {
    position: 'absolute',
    right: 4,
    bottom: 4,
    width: 44,
    height: 44,
    borderRadius: 12,
    backgroundColor: colors.accent,
    alignItems: 'center',
    justifyContent: 'center',
  },
});
