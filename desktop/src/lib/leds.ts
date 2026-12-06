// Spiegel von firmware/leds.py (Python-int() = Math.trunc). Muss Byte-gleich bleiben:
// Änderungen dort → python tools/gen_led_vectors.py → npm test.
export type RGB = [number, number, number];
export interface Leds {
  effect: string;
  brightness: number;
  speed: number;
  colors: RGB[];
  /** null = Bunt (bei press_effect) */
  press_color: RGB | null;
  /** fehlt bei Firmware ≤ 0.8 → wie dort gelesen (migrateLeds) */
  press_effect?: PressEffect;
  press_dur?: number;
  /** Einstellungen je Effekt (Firmware 0.12); fehlt = Standard */
  fx?: Record<string, Record<string, number>>;
  /** Eigenes Muster (Firmware 0.16): je Schritt 9 Farben als "rrggbb"×9 – Listen nur noch von Firmware 0.15 */
  pattern?: PatternStep[];
  pattern_name?: string;
  pattern_speed?: number;
  pattern_mode?: "loop" | "pingpong";
  pattern_transition?: "cut" | "fade";
  pattern_gradient?: boolean;
}

/** Einstellungen je Effekt: Name → [min, max, Standard] – wie FX in firmware/leds.py. */
export const FX: Record<string, Record<string, [number, number, number]>> = {
  rainbow: { width: [1, 10, 5] },
  wave: { width: [1, 10, 5], dir: [0, 3, 0] },
  plasma: { width: [1, 10, 5] },
  comet: { tail: [1, 7, 3] },
  twinkle: { density: [1, 10, 3] },
  breathe: { low: [0, 9, 0] },
  dim: { level: [1, 10, 4] },
};
export const fxValue = (l: Leds, effect: string, name: string): number => l.fx?.[effect]?.[name] ?? FX[effect][name][2];
export type PressEffect = "glow" | "fade" | "ring" | "cross" | "flash" | "off";

export type PatternStep = { seconds: number; colors?: string | RGB[]; color?: RGB };
/** Höchstens so viele Schritte – wie PATTERN_STEPS in firmware/protocol.py (4-KB-Speicher). */
export const PATTERN_STEPS = 24;

/** 9 Farben eines Schritts lesen (Text "rrggbb"×9 oder alte Liste). */
export function stepRgb(step: PatternStep): RGB[] {
  const c = step.colors;
  if (typeof c === "string") return Array.from({ length: 9 }, (_, i) => [0, 2, 4].map((j) => parseInt(c.slice(i * 6 + j, i * 6 + j + 2), 16)) as RGB);
  return Array.from({ length: 9 }, (_, i) => [...(c?.[i] ?? step.color ?? [255, 0, 0])] as RGB);
}

/** 9 Farben → "rrggbb"×9, so wie die Firmware sie speichert. */
export const hexColors = (colors: RGB[]): string => colors.map((c) => c.map((v) => v.toString(16).padStart(2, "0")).join("")).join("");

const WHITE: RGB = [255, 255, 255];
/** Wie firmware/protocol.py _migrate: alte Config ohne press_effect umdeuten. */
export function migrateLeds(l: Leds): Leds {
  if (l.press_effect && l.effect !== "reactive" && l.effect !== "ripple") return l;
  const pc = l.press_color;
  if (l.effect === "reactive") return { ...l, effect: "dim", press_effect: "fade", press_color: pc ?? WHITE, press_dur: l.press_dur ?? 4 };
  if (l.effect === "ripple") return { ...l, effect: "dim", press_effect: "ring", press_dur: l.press_dur ?? 4 };
  return { ...l, press_effect: pc === null ? "off" : "glow", press_color: pc ?? WHITE, press_dur: l.press_dur ?? 4 };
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
const pymod = (a: number, b: number) => { // Python-% für negative Zahlen – ohne (a % b + b) % b, das rundet
  const r = a % b;
  return r < 0 ? r + b : r;
};

export function patternDuration(leds: Leds): number {
  const pattern = leds.pattern?.length ? leds.pattern : [{ seconds: 1, color: [255, 0, 0] as RGB }];
  const order = leds.pattern_mode === "pingpong" && pattern.length > 2
    ? [...pattern, ...pattern.slice(1, -1).reverse()]
    : pattern;
  const speed = Math.max(0.25, Math.min(3, leds.pattern_speed ?? 1));
  return order.reduce((sum, step) => sum + Math.max(0, step.seconds) / speed, 0);
}

export function patternPosition(leds: Leds, t: number) {
  const pattern = leds.pattern?.length ? leds.pattern : [{ seconds: 1, color: [255, 0, 0] as RGB }];
  let order = leds.pattern_mode === "pingpong" && pattern.length > 2
    ? [...pattern, ...pattern.slice(1, -1).reverse()]
    : pattern;
  const speed = Math.max(0.25, Math.min(3, leds.pattern_speed ?? 1));
  const duration = (step: (typeof order)[number]) => step.seconds / speed;
  order = order.filter((step) => step.seconds > 0);
  if (!order.length) {
    const step = pattern[0];
    return { step, next: step, index: 0, progress: 0, fadeProgress: 0, remaining: 0 };
  }
  const cycle = order.reduce((sum, step) => sum + duration(step), 0);
  let pos = pymod(t, cycle);
  let index = 0;
  while (index < order.length - 1 && pos >= duration(order[index])) {
    pos -= duration(order[index]);
    index++;
  }
  const step = order[index];
  const stepDuration = duration(step);
  const fadeDuration = Math.min(0.25, stepDuration / 2);
  const fadeStart = stepDuration - fadeDuration;
  const fadeProgress = leds.pattern_transition === "fade" && pos >= fadeStart
    ? Math.max(0, Math.min(1, (pos - fadeStart) / fadeDuration))
    : 0;
  return { step, next: order[(index + 1) % order.length], index: pattern.indexOf(step), progress: pos / stepDuration, fadeProgress, remaining: stepDuration - pos };
}

export function patternFrame(leds: Leds, t: number): RGB[] {
  const state = patternPosition(leds, t);
  const readColors = stepRgb;
  const gradient = (colors: RGB[]) => leds.pattern_gradient
    ? colors.map((_, i) => mix(colors[0], colors[8], i / 8))
    : colors;
  const current = gradient(readColors(state.step));
  if (state.fadeProgress <= 0) return current;
  const next = gradient(readColors(state.next));
  return current.map((color, i) => mix(color, next[i], state.fadeProgress));
}

export function frame(leds: Leds, t: number, pressed: boolean[], since: number[] = Array(9).fill(NEVER), status?: (RGB | null)[]): RGB[] {
  leds = migrateLeds(leds);
  const { effect, speed, colors } = leds;
  const idx = Array.from({ length: 9 }, (_, i) => i);
  let px: RGB[];
  if (effect === "rainbow") {
    const shift = Math.trunc(t * speed * 20);
    const w = fxValue(leds, "rainbow", "width");
    px = idx.map((i) => wheel((Math.floor((i * 256 * w) / 45) + shift) & 255));
  } else if (effect === "custom") {
    px = patternFrame(leds, t);
  } else if (effect === "static") {
    px = colors.map((c) => [c[0], c[1], c[2]]);
  } else if (effect === "breathe") {
    const lo = fxValue(leds, "breathe", "low") / 10;
    const f = lo + ((1 - lo) * (1 - Math.cos((2 * Math.PI * t * speed) / 12))) / 2;
    px = colors.map((c) => scale(c, f));
  } else if (effect === "dim") {
    const f = 0.02 * fxValue(leds, "dim", "level");
    px = colors.map((c) => scale(c, f));
  } else if (effect === "spectrum") {
    const c = wheel(Math.trunc(t * speed * 20) & 255);
    px = idx.map(() => c);
  } else if (effect === "wave") {
    const shift = Math.trunc(t * speed * 20);
    const step = 8 * fxValue(leds, "wave", "width");
    const d = fxValue(leds, "wave", "dir");
    px = idx.map((i) => {
      const x = i % 3, y = Math.floor(i / 3);
      const pos = [x + y, x, y, Math.abs(x - 1) + Math.abs(y - 1)][d];
      return wheel((shift - pos * step) & 255);
    });
  } else if (effect === "comet") {
    // Faktoren so, dass bei 192 s ganze Runden enden (Effekt-Uhr läuft im Kreis) – wie firmware/leds.py
    const head = pymod(t * speed * 0.75, 8);
    const color = wheel(Math.trunc((t * 28) / 3) & 255);
    const length = fxValue(leds, "comet", "tail");
    px = idx.map(() => scale(color, 0.08));
    RING.forEach((key, k) => {
      const tail = pymod(head - k, 8);
      px[key] = scale(color, tail < length ? Math.max(0, 1 - tail / length) : 0);
    });
  } else if (effect === "plasma") {
    const k = fxValue(leds, "plasma", "width") / 5;
    px = idx.map((i) => {
      const x = i % 3, y = Math.floor(i / 3);
      const v =
        Math.sin(x * 0.9 * k + t * speed * PLASMA_A) + Math.sin(y * 0.9 * k + t * speed * PLASMA_B) + Math.sin((x + y) * 0.7 * k + t * speed * PLASMA_C);
      return wheel(Math.trunc(((v + 3) / 6) * 255) & 255);
    });
  } else if (effect === "twinkle") {
    const pos = t * speed * 3;
    const step = Math.trunc(pos);
    const glow = Math.sin((pos - step) * Math.PI);
    const dens = fxValue(leds, "twinkle", "density");
    px = idx.map((i) => (hash(step * 9 + i) % 10 < dens ? scale(colors[i], glow) : BLACK));
  } else {
    px = idx.map(() => BLACK);
  }
  if (status && effect !== "custom") px = px.map((color, i) => status[i] ?? color);
  return press(leds, px, t, pressed, since);
}

const pcolor = (pc: RGB | null, j: number, t: number): RGB =>
  pc ? [pc[0], pc[1], pc[2]] : wheel((j * 28 + Math.trunc(t * 40)) & 255);

/** Tastendruck-Effekt über dem Grundbild – wie firmware/leds.py press(). */
function press(leds: Leds, px: RGB[], t: number, pressed: boolean[], since: number[]): RGB[] {
  const pe = leds.press_effect;
  const pc = leds.press_color;
  const dur = (leds.press_dur ?? 4) * 0.25;
  const f = pressed.map((p, j) => (p ? 1 : Math.max(0, 1 - since[j] / dur)));
  if (pe === "glow") return px.map((p, i) => (pressed[i] ? pcolor(pc, i, t) : p));
  if (pe === "fade") return px.map((p, i) => (f[i] > 0 ? mix(p, pcolor(pc, i, t), f[i]) : p));
  if (pe === "flash") {
    let j = 0;
    for (let k = 1; k < 9; k++) if (f[k] > f[j]) j = k; // wie Pythons max(): erste stärkste Taste
    if (f[j] <= 0) return px;
    const c = pcolor(pc, j, t);
    return px.map((p) => mix(p, c, f[j]));
  }
  if (pe !== "cross" && pe !== "ring") return px;
  const out = [...px];
  for (let j = 0; j < 9; j++) {
    if (f[j] <= 0) continue;
    const c = pcolor(pc, j, t);
    for (let i = 0; i < 9; i++) {
      const dx = (i % 3) - (j % 3), dy = Math.floor(i / 3) - Math.floor(j / 3);
      let g: number;
      if (pe === "cross") {
        const d = Math.abs(dx) + Math.abs(dy);
        g = d > 1 ? 0 : f[j] * (d === 0 ? 1 : 0.6);
      } else {
        g = Math.max(0, 1 - Math.abs(Math.sqrt(dx * dx + dy * dy) - (1 - f[j]) * 3) / 0.8) * f[j];
      }
      if (g > 0) out[i] = mix(out[i], c, g);
    }
  }
  return out;
}

/** Sekunden der Board-Effekt-Uhr; timeAt = [Board-time_ms, Unix-ms beim Empfang]. */
export function boardTime(nowMs: number, timeAt: [number, number]): number {
  const [boardMs, recvMs] = timeAt;
  return ((boardMs + nowMs - recvMs) % EFFECT_WRAP_MS) / 1000;
}
