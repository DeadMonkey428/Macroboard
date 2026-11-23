<script lang="ts">
  // Soundboard: Bibliothek verwalten und einen Sound für die Taste wählen.
  import { invoke } from "@tauri-apps/api/core";
  import { ask, open } from "@tauri-apps/plugin-dialog";
  import { appState, lastError, setAction, type Sound } from "$lib/store";

  let { selected, onpick }: { selected: string | undefined; onpick: (s: Sound) => void } = $props();
  const lib = $derived($appState?.sounds ?? { sounds: [], master: 1 });

  const run = (p: Promise<unknown>) => p.catch((e) => lastError.set(String(e)));

  async function add() {
    const files = await open({
      multiple: true,
      title: "Sounds hinzufügen",
      filters: [{ name: "Audio", extensions: ["mp3", "wav", "ogg", "flac"] }],
    });
    if (!files?.length) return;
    const ids = await invoke<string[]>("add_sounds", { paths: files }).catch((e) => (lastError.set(String(e)), []));
    // ein einzelner neuer Sound wird gleich der Taste zugewiesen
    const s = ids.length === 1 ? $appState?.sounds.sounds.find((x) => x.id === ids[0]) : undefined;
    if (s) onpick(s);
  }

  function rename(s: Sound, name: string) {
    if (!name.trim() || name.trim() === s.name) return;
    run(invoke("update_sound", { id: s.id, name: name.trim() }));
    // Tasten mit diesem Sound zeigen den neuen Namen (Board-Abbild, OLED)
    for (const [k, a] of Object.entries($appState?.actions.keys ?? {}))
      if (a.kind === "sound" && a.target === s.id) setAction(Number(k), { ...a, label: name.trim() });
  }

  async function remove(s: Sound) {
    const used = Object.values($appState?.actions.keys ?? {}).filter((a) => a.kind === "sound" && a.target === s.id).length;
    const ok = await ask(
      `„${s.name}“ löschen?` + (used ? `\n\n${used === 1 ? "Eine Taste spielt" : `${used} Tasten spielen`} ihn ab – sie werden geleert.` : ""),
      { title: "Sound löschen", kind: "warning", okLabel: "Löschen", cancelLabel: "Abbrechen" },
    );
    if (ok) run(invoke("remove_sound", { id: s.id }));
  }
</script>

<div class="lib">
  <div class="bar">
    <button class="primary" onclick={add}>+ Sounds hinzufügen</button>
    <button onclick={() => run(invoke("stop_sounds"))} title="Alle laufenden Sounds stoppen">■ Alle stoppen</button>
    <label class="master" title="Gesamtlautstärke">
      🔈 <input type="range" min="0" max="1" step="0.05" value={lib.master}
        onchange={(e) => run(invoke("set_sound_master", { volume: Number(e.currentTarget.value) }))} />
    </label>
  </div>

  {#if lib.sounds.length}
    <ul>
      {#each lib.sounds as s (s.id)}
        <li class:active={s.id === selected}>
          <button class="pick" title="Dieser Taste zuweisen" onclick={() => onpick(s)}>{s.id === selected ? "●" : "○"}</button>
          <input class="name" value={s.name} onchange={(e) => rename(s, e.currentTarget.value)} />
          <button title="Probehören / stoppen" onclick={() => run(invoke("play_sound", { id: s.id }))}>▶</button>
          <input class="vol" type="range" min="0" max="1" step="0.05" value={s.volume} title="Lautstärke"
            onchange={(e) => run(invoke("update_sound", { id: s.id, volume: Number(e.currentTarget.value) }))} />
          <button class="del" title="Löschen" onclick={() => remove(s)}>🗑</button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="hint">Noch keine Sounds. MP3, WAV, OGG oder FLAC hinzufügen – oder eine Datei aus dem Explorer direkt auf eine Taste ziehen.</p>
  {/if}
  <p class="hint">Taste drücken spielt den Sound, nochmal drücken stoppt ihn.</p>
</div>

<style>
  .lib { display: flex; flex-direction: column; gap: 8px; }
  .bar { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .master { display: flex; align-items: center; gap: 4px; margin-left: auto; font-size: 13px; color: var(--text-dim); }
  .master input { width: 90px; accent-color: var(--accent); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; max-height: 320px; overflow-y: auto; }
  li {
    display: flex; align-items: center; gap: 6px; padding: 4px 6px;
    border-radius: var(--radius-sm); border: 1px solid var(--border); background: var(--surface);
  }
  li.active { border-color: var(--accent); }
  .pick { color: var(--accent); }
  .name { flex: 1; min-width: 0; background: transparent; border: none; color: var(--text); font: inherit; }
  .name:focus { outline: 1px solid var(--accent); border-radius: 4px; }
  .vol { width: 70px; accent-color: var(--accent); }
  li button { padding: 2px 8px; }
  .hint { margin: 0; }
</style>
