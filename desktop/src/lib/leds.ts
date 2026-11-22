// Spiegel von firmware/leds.py (Python-int() = Math.trunc). Muss Byte-gleich bleiben:
// Änderungen dort → python tools/gen_led_vectors.py → npm test.
export type RGB = [number, number, number];
export interface Leds {
  effect: string;
  brightness: number;
  speed: number;
  colors: RGB[];
  press_color: RGB | null;
}

export const EFFECT_WRAP_MS = 192000;

export function wheel(pos: number): RGB {
  if (pos < 85) return [pos * 3, 255 - pos * 3, 0];
  if (pos < 170) {
    pos -= 85;
    return [255 - pos * 3, 0, pos * 3];
  }
  pos -= 170;
  return [0, pos * 3, 255 - pos * 3];
}

export function frame(leds: Leds, t: number, pressed: boolean[]): RGB[] {
  const { effect, speed, colors } = leds;
  let px: RGB[];
  if (effect === "rainbow") {
    const shift = Math.trunc(t * speed * 20);
    px = Array.from({ length: 9 }, (_, i) => wheel((Math.floor((i * 256) / 9) + shift) & 255));
  } else if (effect === "static") {
    px = colors.map((c) => [c[0], c[1], c[2]]);
  } else if (effect === "breathe") {
    const f = (1 - Math.cos((2 * Math.PI * t * speed) / 12)) / 2;
    px = colors.map((c) => [Math.trunc(c[0] * f), Math.trunc(c[1] * f), Math.trunc(c[2] * f)]);
  } else {
    px = Array.from({ length: 9 }, () => [0, 0, 0]);
  }
  const pc = leds.press_color;
  if (pc !== null) px = px.map((p, i) => (pressed[i] ? [pc[0], pc[1], pc[2]] : p));
  return px;
}

/** Sekunden der Board-Effekt-Uhr; timeAt = [Board-time_ms, Unix-ms beim Empfang]. */
export function boardTime(nowMs: number, timeAt: [number, number]): number {
  const [boardMs, recvMs] = timeAt;
  return ((boardMs + nowMs - recvMs) % EFFECT_WRAP_MS) / 1000;
}
