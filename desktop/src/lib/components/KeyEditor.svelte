<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { appState, keyLayout, setAction, updateConfig, type Action, type KeyEntry } from "$lib/store";
  import { CODE_TO_HID, CONSUMER, HID_NAMES, comboLabel, fits } from "$lib/keys";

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

  // --- Aufnehmen über die physische Tastenposition (KeyboardEvent.code) ---
  let recording = $state(false);
  let rec: number[] = $state([]);
  const down = new Set<string>();

  function startRecording() {
    recording = true;
    rec = [];
    down.clear();
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("keyup", onKey, true);
    window.addEventListener("blur", stopRecording);
  }
  function stopRecording() {
    recording = false;
    window.removeEventListener("keydown", onKey, true);
    window.removeEventListener("keyup", onKey, true);
    window.removeEventListener("blur", stopRecording);
    if (rec.length) setCodes(rec);
  }
  function onKey(e: KeyboardEvent) {
    e.preventDefault(); // auch Esc/Tab/Alt gehören zur Kombination
    e.stopPropagation();
    if (e.type === "keydown") {
      if (e.repeat) return;
      down.add(e.code);
      const hid = CODE_TO_HID[e.code];
      if (hid !== undefined && fits(rec, hid)) rec = [...rec, hid];
    } else {
      down.delete(e.code);
      if (down.size === 0 && rec.length) stopRecording();
    }
  }
  $effect(() => {
    index; // Tastenwechsel beendet eine laufende Aufnahme
    return () => recording && stopRecording();
  });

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
    <button class:active={entry.type === "combo"} onclick={() => entry.type !== "combo" && startRecording()}>⌨ Kombination</button>
    <button class:active={entry.type === "consumer"} onclick={() => setEntry({ type: "consumer", code: 233 })}>🔊 Medien</button>
    <button class:active={entry.type === "host"} onclick={() => setEntry({ type: "host" })}>🚀 Programm</button>
    <button class:active={entry.type === "none"} onclick={() => setEntry({ type: "none" })}>Nichts</button>
  </div>

  {#if entry.type === "combo" || recording}
    <div class="combo" class:rec={recording}>
      {recording ? (rec.length ? comboLabel(rec, $keyLayout) : "Kombination drücken …") : comboLabel(codes, $keyLayout)}
    </div>
    <div class="row">
      <button class="primary" onclick={recording ? stopRecording : startRecording}>
        {recording ? "■ Stopp" : "⏺ Aufnehmen"}
      </button>
      <button onclick={() => setCodes([])}>Leeren</button>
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
