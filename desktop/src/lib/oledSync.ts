// Erzeugt für jede Taste mit OLED ein 72×40-Bild aus ihrem „Gesicht“ und übergibt es an Rust
// (Rust speichert es und schickt es ans Board – auch später ohne Fenster).
import { invoke } from "@tauri-apps/api/core";
import { writable } from "svelte/store";
import { keyFace } from "./labels";
import { iconFor, loadImage } from "./icons";
import { renderFace, toBase64 } from "./oled";
import type { AppState } from "./store";
import { normalizeDoc, type OledDoc } from "./oledDoc";
import { finish, renderBase } from "./oledRender";

/** Zuletzt erzeugtes Bild je Taste – für die Vorschau im Board-Abbild. */
export const oledPreview = writable<Record<number, Uint8Array>>({});

const sent = new Map<number, string>(); // Taste → Gesicht, für das zuletzt ein Bild geschickt wurde

export async function syncOled(s: AppState | null, layout?: Map<string, string>) {
  if (!s?.config || !s.displays?.length) return;
  for (const key of s.displays) {
    const entry = s.config.keys[key];
    const action = s.actions.keys[String(key)];
    const custom = s.oled_custom?.[String(key)];
    if (custom) {
      // Eigenes Design: Rust schickt es selbst; hier nur die Vorschau zeichnen
      const fp = "custom:" + JSON.stringify(custom);
      if (sent.get(key) === fp) continue;
      sent.set(key, fp);
      const doc = normalizeDoc(custom as Partial<OledDoc>);
      const base = await renderBase(doc, entry.type === "host" ? await iconFor(action?.target) : null);
      oledPreview.update((p) => ({ ...p, [key]: finish(base, doc).pages }));
      continue;
    }
    const shown = keyFace(entry, action, layout);
    const face = entry.type === "none" ? { icon: "", text: String(key + 1) } : shown; // wie die Firmware ohne Icon
    const fingerprint = JSON.stringify({ entry, action, face });
    if (sent.get(key) === fingerprint) continue;
    sent.set(key, fingerprint);
    const url = entry.type === "host" ? await iconFor(action?.target) : null;
    const icon = url ? await loadImage(url).catch(() => face.icon) : face.icon;
    const bytes = await renderFace({ icon: icon || undefined, text: face.text });
    oledPreview.update((p) => ({ ...p, [key]: bytes }));
    await invoke("set_oled_icon", { key, entry, action: action ?? null, data: toBase64(bytes) });
  }
}
