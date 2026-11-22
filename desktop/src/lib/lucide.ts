import { icons } from "lucide";

type IconNode = [tag: string, attrs: Record<string, string | number | undefined>][];

// ponytail: Regel trifft 2089 von 2098 Lucide-Dateinamen; Ausreißer wie "arrow-down-0-1" heißen hier "arrow-down-01".
// Aliase (z. B. "alert-circle") bleiben als eigene Namen drin – mehr Suchtreffer.
const toKebab = (pascal: string) =>
  pascal
    .replace(/(?<![0-9])[a-zA-Z](?=[0-9])|[a-z](?=[A-Z])|[0-9](?=[A-Z][a-z])|[A-Z](?=[A-Z][a-z])/g, "$&-")
    .toLowerCase();

const nodes = new Map<string, IconNode>(
  Object.entries(icons as Record<string, IconNode>).map(([k, n]) => [toKebab(k), n]),
);
const names = [...nodes.keys()].sort();

/** Alle Icon-Namen in kebab-case, sortiert. */
export const iconNames = (): string[] => names;

/** Jeder Suchbegriff muss im Namen stecken; Namen, die mit dem ersten Begriff beginnen, zuerst. */
export function searchIcons(query: string, limit = 120): string[] {
  const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!terms.length) return names.slice(0, limit);
  const hits = names.filter((n) => terms.every((t) => n.includes(t)));
  const head = hits.filter((n) => n.startsWith(terms[0]));
  return [...head, ...hits.filter((n) => !n.startsWith(terms[0]))].slice(0, limit);
}

/** Vollständiges SVG (weiße Linien, keine Füllung) oder null für unbekannte Namen. */
export function lucideSvg(name: string, size = 40, strokeWidth = 2): string | null {
  const node = nodes.get(name);
  if (!node) return null;
  const attrs = (a: Record<string, string | number | undefined>) =>
    Object.entries(a)
      .filter(([, v]) => v !== undefined)
      .map(([k, v]) => ` ${k}="${v}"`)
      .join("");
  const body = node.map(([tag, a]) => `<${tag}${attrs(a)}/>`).join("");
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none"` +
    ` stroke="#fff" stroke-width="${strokeWidth}" stroke-linecap="round" stroke-linejoin="round">${body}</svg>`
  );
}

export const svgDataUrl = (svg: string): string => "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);
