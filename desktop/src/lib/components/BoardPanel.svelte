<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { ask, open, save } from "@tauri-apps/plugin-dialog";
  import { appState, lastError } from "$lib/store";

  // --- Firmware ---
  let bundled: string | null = $state(null);
  let progress: { done: number; total: number } | null = $state(null);
  let message = $state("");
  const board = $derived($appState?.fw ?? null);
  const outdated = $derived(!!bundled && !!board && board !== bundled);

  onMount(() => {
    invoke<string | null>("bundled_firmware").then((v) => (bundled = v));
    invoke<boolean>("get_autostart").then((v) => (autostart = v));
    const un = listen<{ done: number; total: number }>("fw_progress", (e) => (progress = e.payload));
    return () => void un.then((f) => f());
  });

  async function update() {
    message = "";
    let drive: string | null = null;
    try {
      const t = await invoke<{ kind: string; drive?: string; macroboard?: boolean }>("update_target");
      if (t.kind === "none") {
        lastError.set("Kein Board gefunden. Abstecken, Taste 1 halten und wieder einstecken (LEDs pulsieren gelb), dann erneut versuchen.");
        return;
      }
      if (t.kind === "drive") {
        const ok = await ask(
          (t.macroboard
            ? `Firmware auf das Laufwerk ${t.drive} kopieren?`
            : `Auf ${t.drive} liegt KEINE MacroBoard-Firmware – vielleicht ein anderes CircuitPython-Gerät.\n\nTrotzdem überschreiben?`) +
            `\n\nsettings.toml und gespeicherte Icons bleiben erhalten.`,
          { title: "Firmware aufs Laufwerk", kind: t.macroboard ? "info" : "warning", okLabel: "Kopieren", cancelLabel: "Abbrechen" },
        );
        if (!ok) return;
        drive = t.drive ?? null;
      }
    } catch (e) {
      lastError.set(String(e));
      return;
    }
    progress = { done: 0, total: 1 };
    try {
      message = await invoke<string>("update_firmware", { drive });
    } catch (e) {
      lastError.set(String(e));
    } finally {
      progress = null;
    }
  }

  // --- OLED-Plätze ---
  let slots: number[] = $state([]);
  const boardSlots = $derived(JSON.stringify($appState?.oled_slots ?? []));
  $effect(() => {
    slots = JSON.parse(boardSlots);
  });
  const changed = $derived(JSON.stringify([...slots].sort()) !== boardSlots);
  const canSlots = $derived(($appState?.proto ?? 0) >= 4 && !$appState?.update_mode);
  async function toggle(k: number, box: HTMLInputElement) {
    if (slots.includes(k)) {
      slots = slots.filter((s) => s !== k);
      return;
    }
    // Platz ohne erkanntes Display: ein leerer Mux-Kanal legt alle Displays am Multiplexer lahm
    if (!$appState?.displays.includes(k)) {
      const ok = await ask(
        `An Taste ${k + 1} wurde bisher kein Display erkannt.\n\nSteckt dort wirklich eins? Ein leerer Platz legt alle ` +
          `Displays am Multiplexer lahm – sie bleiben dann dunkel, bis du den Haken wieder entfernst und das Board ` +
          `ab- und ansteckst.`,
        { title: "OLED-Platz aktivieren?", kind: "warning", okLabel: "Ja, Display steckt", cancelLabel: "Abbrechen" },
      );
      if (!ok) {
        box.checked = false;
        return;
      }
    }
    slots = [...slots, k].sort();
  }
  async function applySlots() {
    try {
      await invoke("set_oled_slots", { slots });
      message = "OLED-Plätze gespeichert – Board startet die Displays neu.";
    } catch (e) {
      lastError.set(String(e));
    }
  }

  // --- Autostart ---
  let autostart = $state(false);
  // --- Sicherung ---
  let backupMsg = $state("");
  const FILTER = [{ name: "MacroBoard-Sicherung", extensions: ["json"] }];
  async function exportBackup() {
    const path = await save({ title: "Sicherung speichern", defaultPath: "MacroBoard-Sicherung.json", filters: FILTER });
    if (path) invoke<string>("export_backup", { path }).then((m) => (backupMsg = m), (e) => lastError.set(String(e)));
  }
  async function importBackup() {
    const path = await open({ title: "Sicherung einspielen", multiple: false, directory: false, filters: FILTER });
    if (typeof path !== "string") return;
    const ok = await ask("Sicherung einspielen?\n\nBelegung, Beleuchtung, Profile, Makros, OLED-Bilder und Sounds werden ersetzt.", {
      title: "Sicherung einspielen", kind: "warning", okLabel: "Einspielen", cancelLabel: "Abbrechen",
    });
    if (ok) invoke<string>("import_backup", { path }).then((m) => (backupMsg = m), (e) => lastError.set(String(e)));
  }

  async function toggleAutostart() {
    await invoke("set_autostart", { on: !autostart });
    autostart = await invoke<boolean>("get_autostart");
  }
</script>

<section>
  <h3>Board</h3>
  <div class="row">
    <span>Firmware</span>
    <span class="mono">{board ?? "—"}</span>
  </div>
  {#if bundled}
    <div class="row">
      <span>In der App</span>
      <span class="mono">{bundled}</span>
    </div>
  {/if}
  {#if progress}
    <progress max={progress.total} value={progress.done}></progress>
  {:else}
    <button class:primary={outdated} disabled={!bundled} onclick={update}>
      {outdated ? "⬆ Firmware aktualisieren" : "Firmware neu aufspielen"}
    </button>
  {/if}
  {#if message}<p class="hint ok">{message}</p>{/if}
  <p class="hint">
    Läuft das Board nicht mehr: abstecken, <b>Taste 1 halten</b> und einstecken (LEDs pulsieren gelb), dann hier
    aktualisieren – die App kopiert die Firmware dann direkt aufs Laufwerk.
  </p>
</section>

{#if $appState?.connection === "connected"}
  <section>
    <h3>OLED-Displays</h3>
    <div class="slots">
      {#each Array(9) as _, k}
        <label class="slot" class:found={$appState?.displays.includes(k)}>
          <input type="checkbox" checked={slots.includes(k)} disabled={!canSlots} onchange={(e) => toggle(k, e.currentTarget)} />
          {k + 1}
        </label>
      {/each}
    </div>
    <p class="hint warn">
      ⚠ Nur Tasten anhaken, an denen wirklich ein Display steckt. Ein leerer Platz legt die Displays am
      Multiplexer lahm (Board läuft weiter) – dann Haken entfernen, übernehmen und Board ab- und anstecken.
      Grün umrandet = Display erkannt.
    </p>
    {#if !canSlots}<p class="hint">Braucht Firmware mit Protokoll v4 im Normalbetrieb.</p>{/if}
    <button class="primary" disabled={!canSlots || !changed} onclick={applySlots}>Übernehmen</button>
  </section>
{/if}

<section>
  <h3>Sicherung</h3>
  <div class="buttons">
    <button onclick={exportBackup}>💾 Exportieren …</button>
    <button onclick={importBackup}>📂 Importieren …</button>
  </div>
  {#if backupMsg}<p class="hint ok">{backupMsg}</p>{/if}
  <p class="hint">Eine Datei mit allem: Belegung, Beleuchtung, Profile, Makros, OLED-Bilder und Sounds – für ein zweites Board oder einen neuen PC.</p>
</section>

<section>
  <label class="check">
    <input type="checkbox" checked={autostart} onchange={toggleAutostart} />
    Mit Windows starten (im Tray)
  </label>
</section>

<style>
  section { display: flex; flex-direction: column; gap: 8px; }
  .row { display: flex; justify-content: space-between; font-size: 13px; color: var(--text-dim); }
  .mono { font-family: var(--font-mono); color: var(--text); }
  progress { width: 100%; accent-color: var(--accent); }
  .slots { display: grid; grid-template-columns: repeat(9, 1fr); gap: 4px; }
  .slot {
    display: flex; flex-direction: column; align-items: center; gap: 2px; font-size: 12px;
    padding: 4px 0; border-radius: 6px; background: var(--surface); border: 1px solid var(--border);
  }
  .slot.found { border-color: var(--ok); }
  .check { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--text-dim); }
  .warn { color: var(--warn); }
  .ok { color: var(--ok); }
  .hint { margin: 0; }
  .buttons { display: flex; gap: 8px; }
</style>
