import { CODE_TO_HID, fits } from "./keys";

/** Nimmt eine Tastenkombination über die physische Position (KeyboardEvent.code) auf. */
export class Recorder {
  active = false;
  codes: number[] = [];
  private down = new Set<string>();

  constructor(private onDone: (codes: number[]) => void) {}

  start() {
    this.active = true;
    this.codes = [];
    this.down.clear();
  }

  /** Übernimmt, was bisher aufgenommen wurde (Stopp-Knopf). */
  stop() {
    if (!this.active) return;
    this.active = false;
    if (this.codes.length) this.onDone(this.codes);
  }

  /** Bricht ab, ohne zu speichern (anderer Reiter, andere Taste). */
  cancel() {
    this.active = false;
  }

  /** true = Ereignis gehört zur Aufnahme und soll geschluckt werden. */
  key(type: "keydown" | "keyup", code: string, repeat: boolean): boolean {
    if (!this.active) return false;
    if (type === "keydown") {
      if (repeat) return true;
      this.down.add(code);
      const hid = CODE_TO_HID[code];
      if (hid !== undefined && fits(this.codes, hid)) this.codes = [...this.codes, hid];
    } else {
      this.down.delete(code);
      // fertig, wenn alles losgelassen ist (Windows verschluckt manchmal das Loslassen von Win → Stopp/Abbruch)
      if (this.down.size === 0 && this.codes.length) this.stop();
    }
    return true;
  }
}
