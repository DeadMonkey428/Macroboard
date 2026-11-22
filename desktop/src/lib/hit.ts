export type Rect = { left: number; top: number; right: number; bottom: number };

/** Index des Rechtecks, das den Punkt enthält (Ränder zählen mit), sonst null. */
export function keyAt(rects: Rect[], x: number, y: number): number | null {
  const i = rects.findIndex((r) => x >= r.left && x <= r.right && y >= r.top && y <= r.bottom);
  return i < 0 ? null : i;
}
