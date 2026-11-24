<script lang="ts" module>
  import { invoke } from "@tauri-apps/api/core";
  export interface Program {
    name: string;
    path: string;
  }
  // einmal pro App-Start laden (Startmenü ändert sich selten)
  let all: Promise<Program[]> | null = null;
  const loadPrograms = () => (all ??= invoke<Program[]>("list_programs").catch(() => []));
</script>

<script lang="ts">
  import { iconFor } from "$lib/icons";
  import Icon from "./Icon.svelte";

  let { selected = "", onpick }: { selected?: string; onpick: (p: Program) => void } = $props();

  let programs: Program[] = $state([]);
  let query = $state("");
  let icons: Record<string, string | null> = $state({});
  loadPrograms().then((p) => (programs = p));

  const shown = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return q ? programs.filter((p) => p.name.toLowerCase().includes(q)) : programs;
  });

  /** Icon erst laden, wenn die Zeile sichtbar wird – sonst kämen Hunderte Anfragen auf einmal. */
  function lazyIcon(el: HTMLElement, path: string) {
    const io = new IntersectionObserver((entries) => {
      if (entries.some((e) => e.isIntersecting)) {
        io.disconnect();
        iconFor(path).then((url) => (icons = { ...icons, [path]: url }));
      }
    });
    io.observe(el);
    return { destroy: () => io.disconnect() };
  }
</script>

<div class="search" style="max-width:none;flex:none">
  <Icon name="search" />
  <input class="input" aria-label="Installierte Programme durchsuchen" placeholder="Installierte Programme durchsuchen …" bind:value={query} />
</div>
<div class="list">
  {#each shown as p (p.path)}
    <div class="li" class:is-on={p.path === selected}>
      <button class="li-main" use:lazyIcon={p.path} aria-pressed={p.path === selected} onclick={() => onpick(p)} title={p.path}>
        {#if icons[p.path]}<img src={icons[p.path]} alt="" />{:else}<span class="app-ico">{p.name.slice(0, 1)}</span>{/if}
        <span class="grow">{p.name}</span>
      </button>
    </div>
  {:else}
    <p class="hint" style="padding:8px">{programs.length ? "Nichts gefunden." : "Lade Programme …"}</p>
  {/each}
</div>

<style>
  img { width: 24px; height: 24px; flex: none; }
</style>
