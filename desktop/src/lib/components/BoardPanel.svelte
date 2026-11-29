<script lang="ts">
  // Optionen: Board/Firmware, OLED-Plätze, Sicherung, Darstellung, Autostart.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { ask, open, save } from "@tauri-apps/plugin-dialog";
  import { appState, lastError } from "$lib/store";
  import { THEMES, theme } from "$lib/theme";
  import Icon from "./Icon.svelte";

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

  // --- Ruhezustand ---
  const prefs = $derived($appState?.prefs ?? { sleep_lock: true, idle_min: 15, music_leds: false, music_source: "bass" as const, music_auto_colors: true, music_sensitivity: 2 as const, music_mixer: false, music_flash_color: [255, 255, 255] as [number, number, number], music_rest_color: [0, 145, 255] as [number, number, number] });
  function setPrefs(change: Partial<{ sleep_lock: boolean; idle_min: number; music_leds: boolean; music_source: "kick" | "bass" | "kick_bass" | "melody"; music_auto_colors: boolean; music_sensitivity: 1 | 2 | 3; music_mixer: boolean; music_flash_color: [number, number, number]; music_rest_color: [number, number, number] }>) {
    invoke("set_sleep_prefs", { prefs: { ...prefs, ...change } }).catch((e) => lastError.set(String(e)));
  }

  // --- Autostart ---
  let autostart = $state(false);
  async function toggleAutostart() {
    await invoke("set_autostart", { on: !autostart });
    autostart = await invoke<boolean>("get_autostart");
  }
</script>

<div class="set-card">
  <div class="set-sec">
    <div class="sec-h">Board</div>
    <div class="kv"><span>Firmware auf dem Board</span><code>{board ?? "—"}</code></div>
    {#if bundled}<div class="kv"><span>In der App</span><code>{bundled}</code></div>{/if}
    {#if progress}
      <div class="fw-bar" role="progressbar" aria-valuenow={progress.done} aria-valuemax={progress.total}>
        <span style="width: {(progress.done / Math.max(1, progress.total)) * 100}%"></span>
      </div>
    {:else}
      <div class="row">
        {#if board && !outdated}<span class="ok-chip"><Icon name="check" />Aktuell</span>{/if}
        <button class="btn" class:btn-primary={outdated} style="margin-left:auto" disabled={!bundled} onclick={update}>
          <Icon name="upload" />{outdated ? "Firmware aktualisieren" : "Firmware neu aufspielen"}
        </button>
        <button class="tip" aria-label="Hilfe zur Firmware" data-tip="Läuft das Board nicht mehr: abstecken, Taste 1 halten und einstecken (LEDs pulsieren gelb), dann hier aktualisieren – die App kopiert die Firmware direkt aufs Laufwerk."><Icon name="info" /></button>
      </div>
    {/if}
    {#if message}<p class="hint ok-text">{message}</p>{/if}
  </div>

  {#if $appState?.connection === "connected"}
    <div class="set-sec">
      <div class="sec-h">OLED-Displays</div>
      <div class="row" style="align-items:flex-start;gap:20px;flex-wrap:wrap">
        <div class="mini-board">
          {#each Array(9) as _, k}
            <label class="mini" class:is-found={$appState?.displays.includes(k)}>
              <input type="checkbox" checked={slots.includes(k)} disabled={!canSlots} onchange={(e) => toggle(k, e.currentTarget)} />{k + 1}
            </label>
          {/each}
        </div>
        <div class="sec" style="flex:1;min-width:220px">
          <div class="ctx-sub">Tasten anhaken, an denen ein Display steckt. Grün umrandet = erkannt.</div>
          <div class="warn-line"><Icon name="warn" />Ein angehakter leerer Platz legt alle Displays lahm – dann Haken entfernen, übernehmen und Board ab- und anstecken.</div>
          {#if !canSlots}<p class="hint">Braucht Firmware mit Protokoll v4 im Normalbetrieb.</p>{/if}
          <button class="btn btn-primary" style="align-self:flex-start" disabled={!canSlots || !changed} onclick={applySlots}>Übernehmen</button>
        </div>
      </div>
    </div>
  {/if}

  <div class="set-sec">
    <div class="sec-h">Sicherung</div>
    <div class="row wrap">
      <button class="btn" onclick={exportBackup}><Icon name="save" />Exportieren …</button>
      <button class="btn" onclick={importBackup}><Icon name="folder" />Importieren …</button>
    </div>
    {#if backupMsg}<p class="hint ok-text">{backupMsg}</p>{/if}
    <div class="ctx-sub">Eine Datei mit Belegung, Beleuchtung, Profilen, Makros, OLED-Bildern und Sounds – für ein zweites Board oder einen neuen PC.</div>
  </div>

  <div class="set-sec">
    <div class="sec-h">Ruhezustand</div>
    <label class="check"><input type="checkbox" checked={prefs.sleep_lock}
      onchange={(e) => setPrefs({ sleep_lock: e.currentTarget.checked })} />LEDs und Displays aus, wenn der PC gesperrt ist</label>
    <div class="row wrap">
      <span class="ctx-sub">Bei Inaktivität ausschalten nach</span>
      <div class="seg" role="group" aria-label="Inaktivität">
        {#each [[0, "Nie"], [5, "5 min"], [15, "15 min"], [30, "30 min"], [60, "60 min"]] as [m, name]}
          <button class:is-on={prefs.idle_min === m} aria-pressed={prefs.idle_min === m} onclick={() => setPrefs({ idle_min: Number(m) })}>{name}</button>
        {/each}
      </div>
    </div>
    <div class="ctx-sub">Schützt die OLEDs vor Einbrennen. Ein Tastendruck oder eine Eingabe am PC weckt das Board.</div>
    {#if ($appState?.proto ?? 99) < 10}<p class="hint warn-text">Braucht Firmware 0.13 – oben aktualisieren.</p>{/if}
  </div>

  <div class="set-sec">
    <div class="sec-h">Darstellung</div>
    <div class="seg" role="group" aria-label="Farbschema" style="flex-wrap:wrap;height:auto;align-self:flex-start">
      {#each THEMES as [k, name, dot]}
        <button class:is-on={$theme === k} aria-pressed={$theme === k} onclick={() => theme.set(k)}><span class="tdot" style="background: {dot}"></span>{name}</button>
      {/each}
    </div>
  </div>

  <div class="set-sec">
    <label class="check"><input type="checkbox" checked={autostart} onchange={toggleAutostart} />Mit Windows starten (im Tray)</label>
  </div>
</div>

<style>
  .fw-bar { height: 6px; border-radius: 3px; background: var(--panel); overflow: hidden; }
  .fw-bar span { display: block; height: 100%; background: var(--accent-grad); transition: width 0.3s; }
  .mini input { margin: 0; accent-color: var(--accent); }
</style>
