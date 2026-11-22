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

<input type="text" placeholder="🔍 Installierte Programme durchsuchen …" bind:value={query} />
<div class="list">
  {#each shown as p (p.path)}
    <button class:active={p.path === selected} use:lazyIcon={p.path} onclick={() => onpick(p)} title={p.path}>
      {#if icons[p.path]}<img src={icons[p.path]} alt="" />{:else}<span class="ph"></span>{/if}
      {p.name}
    </button>
  {:else}
    <p class="hint">{programs.length ? "Nichts gefunden." : "Lade Programme …"}</p>
  {/each}
</div>

<style>
  .list {
    max-height: 240px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 4px;
    background: var(--surface);
  }
  .list button {
    display: flex;
    align-items: center;
    gap: 8px;
    text-align: left;
    padding: 5px 8px;
    border: none;
    background: none;
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .list button:hover { background: var(--surface-2); }
  .list button.active { background: var(--accent-grad); color: #fff; }
  img, .ph { width: 20px; height: 20px; flex: none; }
</style>
