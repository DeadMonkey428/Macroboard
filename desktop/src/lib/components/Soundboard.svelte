<script lang="ts">
  // Soundboard-Seite: alle Sounds als Kacheln – suchen, probehören, verwalten.
  import { invoke } from "@tauri-apps/api/core";
  import { ask, open } from "@tauri-apps/plugin-dialog";
  import { appState, lastError, setAction, type Sound } from "$lib/store";
  import { filterSounds, keysFor } from "$lib/soundboard";
  import { slotLabel } from "$lib/keymap";

  const lib = $derived($appState?.sounds ?? { sounds: [], master: 1 });
  const actions = $derived($appState?.actions.keys ?? {});
  let query = $state("");
  let sort: "name" | "new" = $state("name");
  let editId: string | null = $state(null);
  let playing: string[] = $state([]);
  const shown = $derived(filterSounds(lib.sounds, query, sort));
  const edit = $derived(lib.sounds.find((s) => s.id === editId));

  const run = (p: Promise<unknown>) => p.catch((e) => lastError.set(String(e)));

  // Zweitgerät (virtuelles Mikro): Liste beim Öffnen der Seite holen
  let devices: string[] = $state([]);
  $effect(() => {
    invoke<string[]>("output_devices").then((d) => (devices = d), () => {});
  });

  // Laufende Sounds abfragen, solange die Seite offen ist (Fehler still – nur Anzeige)
  $effect(() => {
    let alive = true;
    const tick = () => invoke<string[]>("playing_sounds").then((p) => alive && (playing = p), () => {});
    tick();
    const t = setInterval(tick, 300);
    return () => {
      alive = false;
      clearInterval(t);
    };
  });

  async function toggle(s: Sound) {
    const on = await invoke<boolean>("play_sound", { id: s.id }).catch((e) => (lastError.set(String(e)), false));
    playing = on ? [...playing, s.id] : playing.filter((x) => x !== s.id);
  }

  async function add() {
    const files = await open({
      multiple: true,
      title: "Sounds hinzufügen",
      filters: [{ name: "Audio", extensions: ["mp3", "wav", "ogg", "flac"] }],
    });
    if (files?.length) run(invoke("add_sounds", { paths: files }));
  }

  function rename(s: Sound, name: string) {
    if (!name.trim() || name.trim() === s.name) return;
    run(invoke("update_sound", { id: s.id, name: name.trim() }));
    // Tasten mit diesem Sound zeigen den neuen Namen (Board-Abbild, OLED)
    for (const k of keysFor(actions, s.id)) setAction(k, { ...actions[k], label: name.trim() });
  }

  async function remove(s: Sound) {
    const used = keysFor(actions, s.id).length;
    const ok = await ask(
      `„${s.name}“ löschen?` + (used ? `\n\n${used === 1 ? "Eine Taste spielt" : `${used} Tasten spielen`} ihn ab – sie werden geleert.` : ""),
      { title: "Sound löschen", kind: "warning", okLabel: "Löschen", cancelLabel: "Abbrechen" },
    );
    if (!ok) return;
    editId = null;
    run(invoke("remove_sound", { id: s.id }));
  }
</script>

<div class="board">
  <div class="bar">
    <h2>🎵 Soundboard</h2>
    <input class="search" type="search" placeholder="🔍 Suchen …" bind:value={query} />
    <select bind:value={sort} title="Sortierung">
      <option value="name">A–Z</option>
      <option value="new">Neueste</option>
    </select>
    <button class="primary" onclick={add}>+ Sounds hinzufügen</button>
    <button onclick={() => { run(invoke("stop_sounds")); playing = []; }} title="Alle laufenden Sounds stoppen">■ Alle stoppen</button>
    <label class="master" title="Gesamtlautstärke">
      🔈 <input type="range" min="0" max="1" step="0.05" value={lib.master}
        onchange={(e) => run(invoke("set_sound_master", { volume: Number(e.currentTarget.value) }))} />
    </label>
  </div>

  <div class="mirror">
    <label>🎙 Auch abspielen auf
      <select value={lib.mirror ?? ""} onchange={(e) => run(invoke("set_sound_mirror", { device: e.currentTarget.value || null }))}>
        <option value="">— nur Lautsprecher —</option>
        {#each devices as d}<option value={d}>{d}</option>{/each}
        {#if lib.mirror && !devices.includes(lib.mirror)}<option value={lib.mirror}>{lib.mirror} (nicht verbunden)</option>{/if}
      </select>
    </label>
    <span class="hint">Für Discord/Teams: einen Eingang von Voicemeeter oder VB-Cable („CABLE Input“) wählen – dein Voice-Chat hört die Sounds dann mit.</span>
  </div>

  {#if edit}
    <div class="edit">
      <input class="name" value={edit.name} title="Name" onchange={(e) => rename(edit, e.currentTarget.value)} />
      <label class="vol" title="Lautstärke dieses Sounds">
        🔈 <input type="range" min="0" max="1" step="0.05" value={edit.volume}
          onchange={(e) => run(invoke("update_sound", { id: edit.id, volume: Number(e.currentTarget.value) }))} />
      </label>
      <button class="del" onclick={() => remove(edit)}>🗑 Löschen</button>
      <button onclick={() => (editId = null)} title="Schließen">✕</button>
    </div>
  {/if}

  {#if !lib.sounds.length}
    <p class="hint">Noch keine Sounds. MP3, WAV, OGG oder FLAC hinzufügen – oder Dateien aus dem Explorer hierher ziehen.</p>
  {:else if !shown.length}
    <p class="hint">Kein Sound passt zu „{query.trim()}“.</p>
  {:else}
    <div class="grid">
      {#each shown as s (s.id)}
        <div class="tile" class:playing={playing.includes(s.id)} class:editing={s.id === editId}>
          <button class="play" title="Abspielen / stoppen" onclick={() => toggle(s)}>
            <span class="icon">{playing.includes(s.id) ? "■" : "▶"}</span>
            <span class="label">{s.name}</span>
            <span class="keys">{keysFor(actions, s.id).map(slotLabel).join(" · ")}</span>
          </button>
          <button class="pen" title="Bearbeiten" onclick={() => (editId = editId === s.id ? null : s.id)}>✎</button>
        </div>
      {/each}
    </div>
  {/if}
  <p class="hint">Klick auf eine Kachel spielt den Sound, nochmal klicken stoppt ihn. Zuweisen an eine Taste: Taste wählen → Reiter „🎵 Sounds“.</p>
</div>

<style>
  .mirror { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; font-size: 13px; }
  .mirror select { margin-left: 6px; max-width: 360px; }
  .mirror .hint { margin: 0; font-size: 12px; }
  .board { display: flex; flex-direction: column; gap: 14px; width: 100%; }
  .bar { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .bar h2 { margin: 0 8px 0 0; font-size: 18px; }
  .search { flex: 1; min-width: 160px; }
  .master, .vol { display: flex; align-items: center; gap: 4px; font-size: 13px; color: var(--text-dim); }
  .master input, .vol input { width: 100px; accent-color: var(--accent); }
  .edit {
    display: flex; align-items: center; gap: 8px; padding: 8px 10px;
    border: 1px solid var(--accent); border-radius: var(--radius-sm); background: var(--surface);
  }
  .edit .name { flex: 1; min-width: 0; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 10px; }
  .tile { position: relative; }
  .play {
    width: 100%; height: 86px; display: flex; flex-direction: column; align-items: flex-start; justify-content: space-between;
    padding: 10px 12px; text-align: left; border-radius: var(--radius-sm); background: var(--surface);
  }
  .tile.editing .play { border-color: var(--accent); }
  .tile.playing .play { border-color: var(--accent-2); box-shadow: 0 0 var(--glow-blur, 12px) var(--accent-2); }
  .icon { color: var(--accent); font-size: 14px; }
  .tile.playing .icon { color: var(--accent-2); }
  .label { font-size: 13px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; width: 100%; }
  .keys { font-size: 11px; color: var(--text-dim); min-height: 1em; }
  .pen { position: absolute; top: 6px; right: 6px; padding: 1px 7px; font-size: 12px; opacity: 0.6; }
  .tile:hover .pen, .tile.editing .pen { opacity: 1; }
  .hint { margin: 0; }
</style>
