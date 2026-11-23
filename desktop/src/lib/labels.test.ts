import { describe, expect, it } from "vitest";
import { keyFace } from "./labels";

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
