<script lang="ts">
  // Aktion „Sounds“: einen Sound für die Taste wählen. Verwalten geschieht auf der Sounds-Seite.
  import { invoke } from "@tauri-apps/api/core";
  import { appState, lastError, type Sound } from "$lib/store";
  import { filterSounds } from "$lib/soundboard";
  import Icon from "./Icon.svelte";

  let { selected, onpick, onopen }: { selected: string | undefined; onpick: (s: Sound) => void; onopen?: () => void } = $props();
  let query = $state("");
  const all = $derived($appState?.sounds.sounds ?? []);
  const shown = $derived(filterSounds(all, query, "name"));
</script>

<div class="card">
  <div class="row">
    <div class="search" style="max-width:none">
      <Icon name="search" />
      <input class="input" aria-label="Sound suchen" placeholder="Sound suchen …" bind:value={query} />
    </div>
    {#if onopen}<button class="btn btn-icon" aria-label="Sounds verwalten" title="Sounds verwalten" onclick={onopen}><Icon name="music" /></button>{/if}
  </div>
  {#if !all.length}
    <p class="hint">Noch keine Sounds. Auf der Sounds-Seite hinzufügen – oder eine Audiodatei aus dem Explorer direkt auf eine Taste ziehen.</p>
  {:else if !shown.length}
    <p class="hint">Kein Sound passt zu „{query.trim()}“.</p>
  {:else}
    <div class="list">
      {#each shown as s (s.id)}
        <div class="li" class:is-on={s.id === selected}>
          <button class="li-main" aria-pressed={s.id === selected} title="Dieser Taste zuweisen" onclick={() => onpick(s)}><span class="grow">{s.name}</span></button>
          <button class="btn btn-sm btn-icon btn-ghost" aria-label="{s.name} probehören" title="Probehören / stoppen"
            onclick={() => invoke("play_sound", { id: s.id }).catch((e) => lastError.set(String(e)))}><Icon name="play" /></button>
        </div>
      {/each}
    </div>
  {/if}
  <div class="info"><Icon name="info" />Taste drücken spielt den Sound, nochmal drücken stoppt ihn.</div>
</div>
