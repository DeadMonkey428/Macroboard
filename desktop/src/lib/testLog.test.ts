import { describe, expect, it } from "vitest";
import { describeAction, pushLog } from "./testLog";

describe("Test-Modus: was wäre passiert?", () => {
  it("beschreibt jede Belegung in Worten", () => {
    expect(describeAction({ type: "combo", codes: [225, 227, 22] })).toMatch(/Shift.*Win.*S tippen$/);
    expect(describeAction({ type: "consumer", code: 233 })).toBe("Lauter");
    const spotify = { kind: "open" as const, target: "C:\\Apps\\Spotify.exe", args: "", label: "Spotify" };
    expect(describeAction({ type: "host" }, spotify)).toBe("Spotify öffnen");
    expect(describeAction({ type: "host" })).toBe("kein Programm gewählt");
    expect(describeAction({ type: "none" })).toBe("nicht belegt");
  });

  it("behält die neuesten 20 Einträge, neueste zuerst", () => {
    let log: number[] = [];
    for (let i = 0; i < 25; i++) log = pushLog(log, i);
    expect(log.length).toBe(20);
    expect([log[0], log[19]]).toEqual([24, 5]);
  });
});
