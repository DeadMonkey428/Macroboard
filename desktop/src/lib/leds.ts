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

const RING = [0, 1, 2, 5, 8, 7, 6, 3];
const NEVER = 1000;
const BLACK: RGB = [0, 0, 0];
const PLASMA_A = (Math.PI * 12) / 96;
const PLASMA_B = (Math.PI * 9) / 96;
const PLASMA_C = (Math.PI * 15) / 96;

const scale = (c: RGB | number[], f: number): RGB => [Math.trunc(c[0] * f), Math.trunc(c[1] * f), Math.trunc(c[2] * f)];
const mix = (a: RGB, b: RGB | number[], f: number): RGB => [
  Math.trunc(a[0] + (b[0] - a[0]) * f),
  Math.trunc(a[1] + (b[1] - a[1]) * f),
  Math.trunc(a[2] + (b[2] - a[2]) * f),
];
const hash = (n: number) => (n * 1103515245 + 12345) % 2147483648; // exakt bis 2^53, reicht für n < 8e6
const pymod = (a: number, b: number) => ((a % b) + b) % b; // Python-% für negative Zahlen

export function frame(leds: Leds, t: number, pressed: boolean[], since: number[] = Array(9).fill(NEVER)): RGB[] {
  const { effect, speed, colors } = leds;
  const pc = leds.press_color;
  const idx = Array.from({ length: 9 }, (_, i) => i);
  let px: RGB[];
  if (effect === "rainbow") {
    const shift = Math.trunc(t * speed * 20);
    px = idx.map((i) => wheel((Math.floor((i * 256) / 9) + shift) & 255));
  } else if (effect === "static") {
    px = colors.map((c) => [c[0], c[1], c[2]]);
  } else if (effect === "breathe") {
    const f = (1 - Math.cos((2 * Math.PI * t * speed) / 12)) / 2;
    px = colors.map((c) => scale(c, f));
  } else if (effect === "spectrum") {
    const c = wheel(Math.trunc(t * speed * 20) & 255);
    px = idx.map(() => c);
  } else if (effect === "wave") {
    const shift = Math.trunc(t * speed * 20);
    px = idx.map((i) => wheel((shift - ((i % 3) + Math.floor(i / 3)) * 40) & 255));
  } else if (effect === "comet") {
    // Faktoren so, dass bei 192 s ganze Runden enden (Effekt-Uhr läuft im Kreis) – wie firmware/leds.py
    const head = pymod(t * speed * 0.75, 8);
    const color = wheel(Math.trunc((t * 28) / 3) & 255);
    px = idx.map(() => scale(color, 0.08));
    RING.forEach((key, k) => {
      const tail = pymod(head - k, 8);
      px[key] = scale(color, tail < 3 ? Math.max(0, 1 - tail / 3) : 0);
    });
  } else if (effect === "plasma") {
    px = idx.map((i) => {
      const x = i % 3, y = Math.floor(i / 3);
      const v =
        Math.sin(x * 0.9 + t * speed * PLASMA_A) + Math.sin(y * 0.9 + t * speed * PLASMA_B) + Math.sin((x + y) * 0.7 + t * speed * PLASMA_C);
      return wheel(Math.trunc(((v + 3) / 6) * 255) & 255);
    });
  } else if (effect === "twinkle") {
    const pos = t * speed * 3;
    const step = Math.trunc(pos);
    const glow = Math.sin((pos - step) * Math.PI);
    px = idx.map((i) => (hash(step * 9 + i) % 4 === 0 ? scale(colors[i], glow) : BLACK));
  } else if (effect === "reactive") {
    const flash = pc ?? [255, 255, 255];
    const dur = 7.5 / speed;
    px = idx.map((i) => mix(scale(colors[i], 0.08), flash, pressed[i] ? 1 : Math.max(0, 1 - since[i] / dur)));
  } else if (effect === "ripple") {
    px = colors.map((c) => scale(c, 0.08));
    for (let j = 0; j < 9; j++) {
      const age = since[j];
      if (age >= 2) continue;
      const radius = age * speed * 1.2;
      const fade = 1 - age / 2;
      const ring = pc ?? wheel((j * 28 + Math.trunc(t * 40)) & 255);
      for (let i = 0; i < 9; i++) {
        const d = Math.sqrt(((i % 3) - (j % 3)) ** 2 + (Math.floor(i / 3) - Math.floor(j / 3)) ** 2);
        const f = Math.max(0, 1 - Math.abs(d - radius) / 0.8) * fade;
        if (f > 0) {
          const lit = scale(ring, f);
          px[i] = [Math.max(px[i][0], lit[0]), Math.max(px[i][1], lit[1]), Math.max(px[i][2], lit[2])];
        }
      }
    }
  } else {
    px = idx.map(() => BLACK);
  }
  if (pc !== null) px = px.map((p, i) => (pressed[i] ? [pc[0], pc[1], pc[2]] : p));
  return px;
}

/** Sekunden der Board-Effekt-Uhr; timeAt = [Board-time_ms, Unix-ms beim Empfang]. */
export function boardTime(nowMs: number, timeAt: [number, number]): number {
  const [boardMs, recvMs] = timeAt;
  return ((boardMs + nowMs - recvMs) % EFFECT_WRAP_MS) / 1000;
}
