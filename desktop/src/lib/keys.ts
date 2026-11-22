// HID-Usages (Page 0x07) ↔ KeyboardEvent.code (W3C UI Events) und Anzeigenamen.
// Namen wie app/macroboard_app/keymap.py.

// [HID, KeyboardEvent.code (leer = keine eigene Taste), Name]
const TABLE: [number, string, string][] = [];
for (let i = 0; i < 26; i++) {
  const c = String.fromCharCode(65 + i);
  TABLE.push([0x04 + i, "Key" + c, c]);
}
for (let i = 0; i < 10; i++) {
  const d = String((i + 1) % 10);
  TABLE.push([0x1e + i, "Digit" + d, d]);
}
for (let i = 0; i < 12; i++) TABLE.push([0x3a + i, "F" + (i + 1), "F" + (i + 1)]);
for (let i = 0; i < 12; i++) TABLE.push([0x68 + i, "F" + (i + 13), "F" + (i + 13)]);
for (let i = 0; i < 9; i++) TABLE.push([0x59 + i, "Numpad" + (i + 1), "Num " + (i + 1)]);
TABLE.push(
  [0x28, "Enter", "Enter"],
  [0x29, "Escape", "Esc"],
  [0x2a, "Backspace", "Backspace"],
  [0x2b, "Tab", "Tab"],
  [0x2c, "Space", "Space"],
  [0x2d, "Minus", "-"],
  [0x2e, "Equal", "="],
  [0x2f, "BracketLeft", "["],
  [0x30, "BracketRight", "]"],
  [0x31, "Backslash", "\\"],
  [0x32, "", "Non-US #"], // ponytail: W3C meldet diese ISO-Taste als "Backslash" (= 0x31), nur manuell wählbar
  [0x33, "Semicolon", ";"],
  [0x34, "Quote", "'"],
  [0x35, "Backquote", "`"],
  [0x36, "Comma", ","],
  [0x37, "Period", "."],
  [0x38, "Slash", "/"],
  [0x39, "CapsLock", "CapsLock"],
  [0x46, "PrintScreen", "PrintScreen"],
  [0x47, "ScrollLock", "ScrollLock"],
  [0x48, "Pause", "Pause"],
  [0x49, "Insert", "Insert"],
  [0x4a, "Home", "Home"],
  [0x4b, "PageUp", "PageUp"],
  [0x4c, "Delete", "Delete"],
  [0x4d, "End", "End"],
  [0x4e, "PageDown", "PageDown"],
  [0x4f, "ArrowRight", "Right"],
  [0x50, "ArrowLeft", "Left"],
  [0x51, "ArrowDown", "Down"],
  [0x52, "ArrowUp", "Up"],
  [0x53, "NumLock", "NumLock"],
  [0x54, "NumpadDivide", "Num /"],
  [0x55, "NumpadMultiply", "Num *"],
  [0x56, "NumpadSubtract", "Num -"],
  [0x57, "NumpadAdd", "Num +"],
  [0x58, "NumpadEnter", "Num Enter"],
  [0x62, "Numpad0", "Num 0"],
  [0x63, "NumpadDecimal", "Num ."],
  [0x64, "IntlBackslash", "Non-US \\"],
  [0x65, "ContextMenu", "Menu"],
  [0x66, "Power", "Power"],
  [0x67, "NumpadEqual", "Num ="],
  [224, "ControlLeft", "Strg"],
  [225, "ShiftLeft", "Shift"],
  [226, "AltLeft", "Alt"],
  [227, "MetaLeft", "Win"],
  [228, "ControlRight", "Strg"],
  [229, "ShiftRight", "Shift"],
  [230, "AltRight", "AltGr"],
  [231, "MetaRight", "Win"],
);

export const CODE_TO_HID: Record<string, number> = Object.fromEntries(
  TABLE.filter(([, code]) => code).map(([hid, code]) => [code, hid]),
);
export const HID_NAMES: Record<number, string> = Object.fromEntries(TABLE.map(([hid, , name]) => [hid, name]));
const HID_TO_CODE: Record<number, string> = Object.fromEntries(TABLE.map(([hid, code]) => [hid, code]));

export const CONSUMER: Record<number, string> = {
  233: "Lauter",
  234: "Leiser",
  226: "Stumm",
  205: "Play/Pause",
  181: "Weiter",
  182: "Zurück",
  402: "Rechner",
};

const isModifier = (c: number) => c >= 224 && c <= 231;
const hex = (c: number) => "0x" + c.toString(16).toUpperCase().padStart(2, "0");

/** z. B. "Strg+Shift+Esc"; layout = navigator.keyboard.getLayoutMap() (code → Zeichen). */
export function comboLabel(codes: number[], layout?: Map<string, string>): string {
  const parts: string[] = [];
  // Reihenfolge Strg, Shift, Alt/AltGr, Win; links/rechts zusammengefasst
  for (const c of codes.filter(isModifier).sort((a, b) => ((a - 224) % 4) - ((b - 224) % 4) || a - b)) {
    if (!parts.includes(HID_NAMES[c])) parts.push(HID_NAMES[c]);
  }
  for (const c of codes) {
    if (isModifier(c)) continue;
    const raw = HID_TO_CODE[c] ? layout?.get(HID_TO_CODE[c])?.trim() : undefined;
    const upper = raw?.toUpperCase();
    // Großschreibung nur, wenn sie ein Zeichen bleibt („ß“ würde sonst zu „SS“)
    const local = upper && raw && upper.length === raw.length ? upper : raw;
    parts.push(local || HID_NAMES[c] || hex(c));
  }
  return parts.join("+");
}

/** Passt `code` noch in die Kombination? (≤ 8 gesamt, ≤ 6 Nicht-Modifier, keine Doppelten) */
export function fits(codes: number[], code: number): boolean {
  if (codes.length >= 8 || codes.includes(code)) return false;
  return isModifier(code) || codes.filter((c) => !isModifier(c)).length < 6;
}
