<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { appState, keyLayout, setAction, updateConfig, type Action, type KeyEntry } from "$lib/store";
  import { CONSUMER, HID_NAMES, comboLabel, fits } from "$lib/keys";
  import { Recorder } from "$lib/recorder";

  let { index }: { index: number } = $props();

  const MODS: [number, string][] = [
    [224, "Strg L"], [228, "Strg R"], [225, "Shift L"], [229, "Shift R"],
    [226, "Alt"], [230, "AltGr"], [227, "Win L"], [231, "Win R"],
  ];
  const KEY_LIST = Object.entries(HID_NAMES)
    .map(([c, n]) => [Number(c), n] as [number, string])
    .filter(([c]) => c < 224)
    .sort((a, b) => a[0] - b[0]);

  const entry: KeyEntry = $derived($appState?.config?.keys[index] ?? { type: "none" });
  const action: Action | undefined = $derived($appState?.actions.keys[String(index)]);
  const codes: number[] = $derived(entry.type === "combo" ? entry.codes : []);

  function setEntry(e: KeyEntry) {
    updateConfig((c) => (c.keys[index] = e));
  }
  function setCodes(next: number[]) {
    setEntry(next.length ? { type: "combo", codes: next } : { type: "none" });
  }
  function toggleMod(m: number) {
    if (codes.includes(m)) setCodes(codes.filter((c) => c !== m));
    else if (fits(codes, m)) setCodes([m, ...codes]);
  }
  let pick = $state(4);
  function addKey() {
    if (fits(codes, pick)) setCodes([...codes, pick]);
  }

  // --- Aufnehmen über die physische Tastenposition (Logik in recorder.ts, getestet) ---
  let recording = $state(false);
  let rec: number[] = $state([]);
  let recIndex = 0; // Taste, für die gerade aufgenommen wird (gesetzt in startRecording)
  const recorder = new Recorder((codes) => updateConfig((c) => (c.keys[recIndex] = { type: "combo", codes })));

  function sync() {
    recording = recorder.active;
    rec = recorder.codes;
    if (!recording) detach();
  }
  function onKey(e: KeyboardEvent) {
    if (recorder.key(e.type as "keydown" | "keyup", e.code, e.repeat)) {
      e.preventDefault(); // auch Esc/Tab/Alt gehören zur Kombination
      e.stopPropagation();
    }
    sync();
  }
  function detach() {
    window.removeEventListener("keydown", onKey, true);
    window.removeEventListener("keyup", onKey, true);
  }
  function startRecording() {
    recIndex = index;
    recorder.start();
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("keyup", onKey, true);
    sync();
  }
  function stopRecording() {
    recorder.stop();
    sync();
  }
  function cancelRecording() {
    recorder.cancel();
    sync();
  }
  $effect(() => {
    index; // andere Taste gewählt → laufende Aufnahme verwerfen (nie auf die neue Taste schreiben)
    return cancelRecording;
  });

  /** Reiter wechseln: Aufnahme abbrechen, dann Art setzen. */
  function choose(e: KeyEntry) {
    cancelRecording();
    setEntry(e);
  }

  // --- Programm öffnen ---
  let target = $state("");
  let args = $state("");
  let label = $state("");
  $effect(() => {
    target = action?.target ?? "";
    args = action?.args ?? "";
    label = action?.label ?? "";
  });
  function saveAction() {
    if (entry.type !== "host") setEntry({ type: "host" });
    setAction(index, target.trim() ? { kind: "open", target: target.trim(), args, label: label.trim() } : null);
  }
  async function browse() {
    const f = await open({ multiple: false, directory: false, title: "Programm oder Datei wählen" });
    if (typeof f === "string") {
      target = f;
      saveAction();
    }
  }
</script>

<section>
  <h3>Taste {index + 1}</h3>
  <div class="seg">
    <button class:active={recording || entry.type === "combo"} onclick={() => entry.type !== "combo" && !recording && startRecording()}>⌨ Kombination</button>
    <button class:active={!recording && entry.type === "consumer"} onclick={() => choose({ type: "consumer", code: 233 })}>🔊 Medien</button>
    <button class:active={!recording && entry.type === "host"} onclick={() => choose({ type: "host" })}>🚀 Programm</button>
    <button class:active={!recording && entry.type === "none"} onclick={() => choose({ type: "none" })}>Nichts</button>
  </div>

  {#if entry.type === "combo" || recording}
    <div class="combo" class:rec={recording}>
      {recording ? (rec.length ? comboLabel(rec, $keyLayout) : "Kombination drücken …") : comboLabel(codes, $keyLayout)}
    </div>
    <div class="row">
      <button class="primary" onclick={recording ? stopRecording : startRecording}>
        {recording ? "■ Übernehmen" : "⏺ Aufnehmen"}
      </button>
      {#if recording}
        <button onclick={cancelRecording}>Abbrechen</button>
      {:else}
        <button onclick={() => setCodes([])}>Leeren</button>
      {/if}
    </div>
    <div class="row">
      {#if recording}<p class="hint">Kombination drücken. Bei Win-Kombinationen fängt Windows das Loslassen manchmal ab – dann „Übernehmen“.</p>{/if}
    </div>
    <p class="hint">Von Hand – für Kombinationen, die Windows abfängt (Win+D, Alt+Tab) und F13–F24:</p>
    <div class="chips">
      {#each MODS as [m, name]}
        <button class:active={codes.includes(m)} onclick={() => toggleMod(m)}>{name}</button>
      {/each}
    </div>
    <div class="row">
      <select bind:value={pick}>
        {#each KEY_LIST as [c, n]}<option value={c}>{n}</option>{/each}
      </select>
      <button onclick={addKey}>+ Taste</button>
    </div>
  {:else if entry.type === "consumer"}
    <div class="chips">
      {#each Object.entries(CONSUMER) as [c, n]}
        <button class:active={entry.code === Number(c)} onclick={() => setEntry({ type: "consumer", code: Number(c) })}>{n}</button>
      {/each}
    </div>
    <p class="hint">Lauter und Leiser wiederholen sich beim Halten.</p>
  {:else if entry.type === "host"}
    <div class="row">
      <input type="text" placeholder="Pfad, Ordner oder https://…" bind:value={target} onchange={saveAction} />
      <button onclick={browse}>Durchsuchen…</button>
    </div>
    <input type="text" placeholder="Startparameter (optional)" bind:value={args} onchange={saveAction} />
    <input type="text" placeholder="Anzeigename (optional)" bind:value={label} onchange={saveAction} />
    <p class="hint">Startet am PC, solange MacroBoard im Tray läuft.</p>
  {:else}
    <p class="hint">Diese Taste tut nichts.</p>
  {/if}
</section>

<style>
  section { display: flex; flex-direction: column; gap: 10px; }
  .seg { display: grid; grid-template-columns: repeat(4, 1fr); gap: 6px; }
  .seg button { padding: 8px 4px; font-size: 12px; }
  .combo {
    font-family: var(--font-mono);
    font-size: 16px;
    padding: 12px;
    text-align: center;
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--border);
    min-height: 46px;
  }
  .combo.rec { border-color: var(--accent-2); box-shadow: 0 0 12px rgba(255, 46, 136, 0.4); }
  .row { display: flex; gap: 8px; align-items: center; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chips button { padding: 4px 10px; font-size: 12px; border-radius: 999px; }
  .hint { margin: 0; }
</style>
