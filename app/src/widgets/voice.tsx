import Ionicons from "@expo/vector-icons/Ionicons";
import { Pressable, StyleSheet, Text, View } from "react-native";

import { useDeck } from "../DeckContext";
import { colors, radius } from "../theme";
import { pressedStyle } from "../ui";
import { useVoice } from "../useVoice";
import { WidgetProps } from "./types";

/** Großer Mikro-Knopf: Befehl sagen, darunter was verstanden wurde. */
export function VoiceWidget({ width, height }: WidgetProps) {
  const deck = useDeck();
  const v = useVoice(deck);
  // breite, flache Leiste: Mikro links, Text rechts
  const bar = width > height * 2.4 && height >= 56;
  const small = !bar && (width < 140 || height < 140);
  const disabled = !deck.voice?.available;
  const active = v.status === "listening";
  const result = deck.voice?.say;
  const heard = deck.voice?.heard;

  return (
    <Pressable
      onPress={v.listen}
      disabled={disabled}
      accessibilityRole="button"
      accessibilityLabel={`Sprachbefehl: ${v.label}`}
      style={({ pressed }) => [
        styles.root,
        bar && styles.bar,
        active && styles.active,
        disabled && { opacity: 0.5 },
        pressed && pressedStyle,
      ]}
    >
      <View
        style={[
          styles.ring,
          bar && styles.ringBar,
          active && {
            borderColor: colors.bg,
            transform: [{ scale: 1 + Math.min(v.level * 6, 0.35) }],
          },
        ]}
      >
        <Ionicons
          name={
            v.status === "thinking"
              ? "ellipsis-horizontal"
              : active
                ? "mic"
                : "mic-outline"
          }
          size={small ? 26 : 34}
          color={active ? colors.bg : colors.accent}
        />
      </View>
      {!small ? (
        <View style={bar ? styles.barText : styles.colText}>
          <Text
            style={[
              styles.label,
              bar && styles.left,
              active && { color: colors.bg },
            ]}
            numberOfLines={2}
          >
            {v.busy || v.status !== "idle" || !result ? v.label : result}
          </Text>
          {heard && !v.busy && !active ? (
            <Text
              style={[
                styles.heard,
                bar && styles.left,
                deck.voice?.ok === false && { color: colors.warn },
              ]}
              numberOfLines={2}
            >
              „{heard}“
            </Text>
          ) : null}
        </View>
      ) : null}
    </Pressable>
  );
}

const styles = StyleSheet.create({
  root: {
    flex: 1,
    backgroundColor: colors.tile,
    borderRadius: radius.tile,
    alignItems: "center",
    justifyContent: "center",
    padding: 12,
    gap: 8,
  },
  bar: {
    flexDirection: "row",
    justifyContent: "flex-start",
    paddingHorizontal: 16,
    gap: 14,
  },
  active: { backgroundColor: colors.accent },
  ringBar: { width: 48, height: 48, borderRadius: 24 },
  colText: { alignItems: "center", gap: 4 },
  barText: { flex: 1, gap: 2 },
  ring: {
    width: 64,
    height: 64,
    borderRadius: 32,
    borderWidth: 2,
    borderColor: colors.line,
    alignItems: "center",
    justifyContent: "center",
  },
  label: {
    color: colors.text,
    fontSize: 15,
    fontWeight: "600",
    textAlign: "center",
  },
  heard: { color: colors.textDim, fontSize: 13, textAlign: "center" },
  left: { textAlign: "left" },
});
