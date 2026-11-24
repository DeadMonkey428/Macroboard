import { describe, expect, it } from "vitest";
import { keyFace, keyGlyph, toggleOn } from "./labels";

describe("keyFace", () => {
  it("zeigt Kombination, Medientaste und Nichts", () => {
    expect(keyFace({ type: "combo", codes: [224, 225, 41] })).toEqual({ icon: "⌨", text: "Strg+Shift+Esc" });
    expect(keyFace({ type: "consumer", code: 233 })).toEqual({ icon: "🔊", text: "Lauter" });
    expect(keyFace({ type: "consumer", code: 205 }).text).toBe("Play/Pause");
    expect(keyFace({ type: "none" })).toEqual({ icon: "", text: "—" });
    expect(keyFace({ type: "layer" })).toEqual({ icon: "⇧", text: "Ebene 2" });
    const m = { kind: "macro" as const, target: "", args: "", label: "", steps: [{ text: "x" }] };
    expect(keyFace({ type: "host" }, m)).toEqual({ icon: "🧩", text: "Makro" });
    expect(keyFace({ type: "host" }, { ...m, label: "Signatur" }).text).toBe("Signatur");
  });

  it("zeigt bei Programmen den Namen, sonst den Dateinamen ohne Endung", () => {
    const a = { kind: "open" as const, target: "C:\\Apps\\Discord.lnk", args: "", label: "" };
    expect(keyFace({ type: "host" }, a)).toEqual({ icon: "🚀", text: "Discord" });
    expect(keyFace({ type: "host" }, { ...a, label: "Chat" }).text).toBe("Chat");
    expect(keyFace({ type: "host" }, { ...a, target: "https://github.com/" }).icon).toBe("🌐");
    expect(keyFace({ type: "host" }, { ...a, target: "https://github.com/" }).text).toBe("github.com");
    expect(keyFace({ type: "host" })).toEqual({ icon: "🚀", text: "Programm wählen" });
    // Store-App ohne Anzeigename: nicht „Microsoft“ (Anfang der App-ID), sondern der lesbare Teil
    const store = { ...a, target: "shell:AppsFolder\\5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App" };
    expect(keyFace({ type: "host" }, store).text).toBe("WhatsAppDesktop");
    expect(keyFace({ type: "host" }, { ...a, target: "shell:AppsFolder\\{6D809377-6AF0}\\7-Zip\\7zFM.exe" }).text).toBe("7zFM");
    expect(keyFace({ type: "host" }, { ...a, target: "calc.exe" })).toEqual({ icon: "🧮", text: "Rechner" });
    expect(keyFace({ type: "host" }, { ...a, target: "ms-settings:" })).toEqual({ icon: "⚙", text: "Einstellungen" });
  });
});

describe("keyGlyph", () => {
  const act = (kind: "open" | "sound" | "mic" | "macro", target = "") => ({ kind, target, args: "", label: "" });
  it("wählt das SVG-Icon nach Art der Belegung", () => {
    expect(keyGlyph({ type: "none" })).toBe("none");
    expect(keyGlyph({ type: "combo", codes: [4] })).toBe("kbd");
    expect(keyGlyph({ type: "layer" })).toBe("layer");
    expect(keyGlyph({ type: "consumer", code: 205 })).toBe("playpause");
    expect(keyGlyph({ type: "consumer", code: 181 })).toBe("next");
    expect(keyGlyph({ type: "consumer", code: 182 })).toBe("prev");
    expect(keyGlyph({ type: "consumer", code: 233 })).toBe("volup");
    expect(keyGlyph({ type: "consumer", code: 234 })).toBe("voldown");
    expect(keyGlyph({ type: "consumer", code: 226 })).toBe("mute");
    expect(keyGlyph({ type: "consumer", code: 402 })).toBe("rocket");
    expect(keyGlyph({ type: "host" }, act("sound", "x"))).toBe("music");
    expect(keyGlyph({ type: "host" }, act("mic"))).toBe("mic");
    expect(keyGlyph({ type: "host" }, act("macro"))).toBe("macro");
    expect(keyGlyph({ type: "host" }, act("open", "https://x.ch"))).toBe("globe");
    expect(keyGlyph({ type: "host" }, act("open", "C:\a.exe"))).toBe("rocket");
    expect(keyGlyph({ type: "host" })).toBe("rocket");
  });
});

describe("Text, Webseite, System", () => {
  const a = (kind: "text" | "web" | "system", target: string, label = "", args = "") => ({ kind, target, args, label });
  it("zeigt Name, Icon und Glyph", () => {
    expect(keyFace({ type: "host" }, a("text", "Viele Grüße und einen schönen Tag"))).toEqual({ icon: "💬", text: "Viele Grüße …" });
    expect(keyFace({ type: "host" }, a("text", "Hi", "Gruß")).text).toBe("Gruß");
    expect(keyFace({ type: "host" }, a("web", "https://www.github.com/x"))).toEqual({ icon: "🌐", text: "github.com" });
    expect(keyFace({ type: "host" }, a("web", "github.com")).text).toBe("github.com");
    expect(keyFace({ type: "host" }, a("system", "lock"))).toEqual({ icon: "🔒", text: "Sperren" });
    expect(keyGlyph({ type: "host" }, a("text", "x"))).toBe("text");
    expect(keyGlyph({ type: "host" }, a("web", "x"))).toBe("globe");
    expect(keyGlyph({ type: "host" }, a("system", "sleep"))).toBe("moon");
    expect(keyGlyph({ type: "host" }, a("system", "taskmgr"))).toBe("window");
  });
});

describe("Umschalt-Taste", () => {
  const st = [{ label: "Mikro an", color: [0, 200, 0] as [number, number, number] }, { label: "Stumm", color: [255, 0, 0] as [number, number, number] }];
  const t = (target: string) => ({ kind: "toggle" as const, target, args: "", label: "", states: st });
  it("zeigt den aktuellen Zustand", () => {
    expect(keyGlyph({ type: "host" }, t("mic"))).toBe("toggle");
    expect(keyFace({ type: "host" }, t("mic"))).toEqual({ icon: "🔁", text: "Mikro an" });
    expect(toggleOn({ audio: { mic: true, speaker: null }, toggles: {} }, "3", t("mic"))).toBe(true);
    expect(toggleOn({ audio: { mic: null, speaker: null }, toggles: {} }, "3", t("mic"))).toBeNull();
    expect(toggleOn({ audio: { mic: true, speaker: null }, toggles: { "3": true } }, "3", t("keys"))).toBe(true);
    expect(toggleOn({ audio: { mic: true, speaker: null }, toggles: {} }, "3", t("keys"))).toBe(false);
    expect(toggleOn({ audio: { mic: true, speaker: null }, toggles: {} }, "3", { kind: "mic", target: "", args: "", label: "" })).toBeNull();
  });
});
