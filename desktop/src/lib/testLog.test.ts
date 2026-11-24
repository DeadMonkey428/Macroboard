import { describe, expect, it } from "vitest";
import { describeAction, pushLog } from "./testLog";
import { keyFace } from "./labels";
import { isAppEntry, isMicKey, isSoundKey } from "./apps";

describe("Test-Modus: was wäre passiert?", () => {
  it("beschreibt jede Belegung in Worten", () => {
    expect(describeAction({ type: "combo", codes: [225, 227, 22] })).toMatch(/Shift.*Win.*S tippen$/);
    expect(describeAction({ type: "consumer", code: 233 })).toBe("Lauter");
    const spotify = { kind: "open" as const, target: "C:\\Apps\\Spotify.exe", args: "", label: "Spotify" };
    expect(describeAction({ type: "host" }, spotify)).toBe("Spotify öffnen");
    expect(describeAction({ type: "host" })).toBe("kein Programm gewählt");
    expect(describeAction({ type: "none" })).toBe("nicht belegt");
    expect(describeAction({ type: "layer" })).toBe("Ebene 2 (solange gehalten)");
    const m = { kind: "macro" as const, target: "", args: "", label: "Gruss", steps: [] };
    expect(describeAction({ type: "host" }, m)).toBe("Makro „Gruss“ abspielen");
    expect(isAppEntry({ type: "host" }, m)).toBe(false);
  });

  it("Sound-Tasten: eigenes Gesicht, eigener Reiter, eigener Text", () => {
    const horn = { kind: "sound" as const, target: "s1", args: "", label: "Airhorn" };
    expect(keyFace({ type: "host" }, horn)).toEqual({ icon: "🔊", text: "Airhorn" });
    expect(describeAction({ type: "host" }, horn)).toBe("Sound „Airhorn“ abspielen");
    expect(isSoundKey({ type: "host" }, horn)).toBe(true);
    expect(isAppEntry({ type: "host" }, horn)).toBe(false); // gehört nicht zu „Applikationen“
    const calc = { kind: "open" as const, target: "calc.exe", args: "", label: "" };
    expect([isSoundKey({ type: "host" }, calc), isAppEntry({ type: "host" }, calc)]).toEqual([false, true]);
  });

  it("Mikro-Tasten: eigenes Gesicht, gehören zu „Medien“, nicht zu „Applikationen“", () => {
    const mic = { kind: "mic" as const, target: "", args: "", label: "" };
    expect(keyFace({ type: "host" }, mic)).toEqual({ icon: "🎤", text: "Mikro" });
    expect(describeAction({ type: "host" }, mic)).toBe("Mikro stumm/an umschalten");
    expect(isMicKey({ type: "host" }, mic)).toBe(true);
    expect(isMicKey({ type: "none" }, mic)).toBe(false);
    expect(isAppEntry({ type: "host" }, mic)).toBe(false);
  });

  it("behält die neuesten 20 Einträge, neueste zuerst", () => {
    let log: number[] = [];
    for (let i = 0; i < 25; i++) log = pushLog(log, i);
    expect(log.length).toBe(20);
    expect([log[0], log[19]]).toEqual([24, 5]);
  });
});

describe("Test-Modus: neue Arten", () => {
  const a = (kind: "text" | "web" | "system", target: string) => ({ kind, target, args: "", label: "" });
  it("beschreibt Text, Webseite und System", () => {
    expect(describeAction({ type: "host" }, a("text", "Hallo"))).toBe("Text „Hallo“ tippen");
    expect(describeAction({ type: "host" }, a("web", "https://github.com"))).toBe("github.com öffnen");
    expect(describeAction({ type: "host" }, a("system", "lock"))).toBe("Sperren");
    expect(isAppEntry({ type: "host" }, a("text", "x"))).toBe(false);
    expect(isAppEntry({ type: "host" }, a("web", "x"))).toBe(false);
    expect(isAppEntry({ type: "host" }, a("system", "lock"))).toBe(false);
  });
});

describe("Test-Modus: Umschalt-Taste", () => {
  it("nennt beide Zustände", () => {
    const states = [{ label: "An", color: [0, 0, 0] as [number, number, number] }, { label: "Aus", color: [0, 0, 0] as [number, number, number] }];
    expect(describeAction({ type: "host" }, { kind: "toggle", target: "keys", args: "", label: "", states })).toBe("Umschalten: An ↔ Aus");
  });
});
