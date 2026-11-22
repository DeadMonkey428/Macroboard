import { describe, expect, it } from "vitest";
import { iconNames, lucideSvg, searchIcons, svgDataUrl } from "./lucide";

describe("iconNames", () => {
  it("liefert alle Lucide-Namen in kebab-case, sortiert", () => {
    const names = iconNames();
    expect(names).toContain("volume-2");
    expect(names).toContain("mic");
    expect(names).toContain("play");
    expect(names.length).toBeGreaterThan(1000);
    expect([...names].sort()).toEqual(names);
  });

  it("trennt Ziffern wie Lucide ab", () => {
    const names = iconNames();
    expect(names).toContain("clock-10");
    expect(names).toContain("columns-3-cog");
    expect(names).toContain("grid-2x2");
    expect(names).toContain("calendar-x-2");
    expect(names).not.toContain("volume2");
  });
});

describe("searchIcons", () => {
  it("setzt Treffer mit passendem Anfang nach vorn", () => {
    const r = searchIcons("vol");
    expect(r.length).toBeGreaterThan(0);
    expect(r[0].startsWith("vol")).toBe(true);
    const firstOther = r.findIndex((n) => !n.startsWith("vol"));
    if (firstOther >= 0) expect(r.slice(firstOther).every((n) => !n.startsWith("vol"))).toBe(true);
  });

  it("verlangt jeden Suchbegriff, ohne Groß/klein", () => {
    const r = searchIcons("Mic OFF");
    expect(r).toContain("mic-off");
    expect(r.every((n) => n.includes("mic") && n.includes("off"))).toBe(true);
  });

  it("liefert ohne Suche die ersten limit Namen", () => {
    expect(searchIcons("")).toHaveLength(120);
    expect(searchIcons("  ", 10)).toEqual(iconNames().slice(0, 10));
  });
});

describe("lucideSvg", () => {
  it("baut weißes SVG in gewünschter Größe", () => {
    const svg = lucideSvg("play")!;
    expect(svg).toContain("<svg");
    expect(svg).toContain('xmlns="http://www.w3.org/2000/svg"');
    expect(svg).toContain('width="40"');
    expect(svg).toContain('stroke="#fff"');
    expect(svg).toContain('fill="none"');
    expect(svg).toContain('viewBox="0 0 24 24"');
    expect(svg).toContain("<path");
    expect(lucideSvg("play", 16, 1.5)).toContain('stroke-width="1.5"');
  });

  it("gibt null für unbekannte Namen", () => {
    expect(lucideSvg("nope")).toBeNull();
  });
});

describe("svgDataUrl", () => {
  it("kodiert das SVG verlustfrei", () => {
    const svg = lucideSvg("mic")!;
    const url = svgDataUrl(svg);
    const prefix = "data:image/svg+xml;charset=utf-8,";
    expect(url.startsWith(prefix)).toBe(true);
    expect(decodeURIComponent(url.slice(prefix.length))).toBe(svg);
  });
});
