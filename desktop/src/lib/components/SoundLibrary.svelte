<script lang="ts">
  // Reiter „Sounds“: einen Sound für die Taste wählen. Verwalten geschieht auf der Soundboard-Seite.
  import { invoke } from "@tauri-apps/api/core";
  import { appState, lastError, type Sound } from "$lib/store";
  import { filterSounds } from "$lib/soundboard";

  let { selected, onpick, onopen }: { selected: string | undefined; onpick: (s: Sound) => void; onopen?: () => void } = $props();
  let query = $state("");
  const all = $derived($appState?.sounds.sounds ?? []);
  const shown = $derived(filterSounds(all, query, "name"));
</script>

<div class="lib">
  <div class="bar">
    <input type="search" placeholder="🔍 Sound suchen …" bind:value={query} />
    {#if onopen}<button onclick={onopen} title="Alle Sounds verwalten">🎵 Soundboard</button>{/if}
  </div>

  {#if !all.length}
    <p class="hint">Noch keine Sounds. Auf der Soundboard-Seite hinzufügen – oder eine Audiodatei aus dem Explorer direkt auf eine Taste ziehen.</p>
  {:else if !shown.length}
    <p class="hint">Kein Sound passt zu „{query.trim()}“.</p>
  {:else}
    <ul>
      {#each shown as s (s.id)}
        <li class:active={s.id === selected}>
          <button class="pick" title="Dieser Taste zuweisen" onclick={() => onpick(s)}>
            <span class="dot">{s.id === selected ? "●" : "○"}</span>{s.name}
          </button>
          <button title="Probehören / stoppen" onclick={() => invoke("play_sound", { id: s.id }).catch((e) => lastError.set(String(e)))}>▶</button>
        </li>
      {/each}
    </ul>
  {/if}
  <p class="hint">Taste drücken spielt den Sound, nochmal drücken stoppt ihn.</p>
</div>

<style>
  .lib { display: flex; flex-direction: column; gap: 8px; }
  .bar { display: flex; gap: 8px; }
  .bar input { flex: 1; min-width: 0; }
  ul {
    list-style: none; margin: 0; padding: 4px; display: flex; flex-direction: column; gap: 3px;
    max-height: 260px; overflow-y: scroll; scrollbar-width: thin; scrollbar-color: var(--accent) transparent;
    border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface);
  }
  li { display: flex; align-items: center; gap: 4px; flex: none; }
  .pick {
    flex: 1; min-width: 0; display: flex; gap: 8px; padding: 4px 8px; text-align: left; font-size: 13px;
    overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  }
  li.active .pick { border-color: var(--accent); }
  .dot { color: var(--accent); }
  li button:last-child { padding: 4px 8px; }
  .hint { margin: 0; }
</style>
