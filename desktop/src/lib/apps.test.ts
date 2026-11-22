import { describe, expect, it } from "vitest";
import { APPS, activeApp } from "./apps";

describe("activeApp", () => {
  it("erkennt ein Preset am Ziel, unabhängig von Groß-/Kleinschreibung", () => {
    expect(activeApp({ type: "host" }, { kind: "open", target: "CALC.exe", args: "", label: "" })?.name).toBe("Rechner");
    expect(activeApp({ type: "host" }, { kind: "open", target: "C:\\x\\eigen.exe", args: "", label: "" })).toBeUndefined();
    expect(activeApp({ type: "host" })).toBeUndefined();
  });

  it("zeigt den alten Rechner-Medien-Code (402) als Rechner", () => {
    expect(activeApp({ type: "consumer", code: 402 })?.name).toBe("Rechner");
    expect(activeApp({ type: "consumer", code: 233 })).toBeUndefined();
  });

  it("hat eindeutige Namen und Ziele", () => {
    expect(new Set(APPS.map((a) => a.name)).size).toBe(APPS.length);
    expect(new Set(APPS.map((a) => a.target.toLowerCase())).size).toBe(APPS.length);
  });
});
