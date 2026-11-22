<script lang="ts">
  import { lucideSvg, searchIcons, svgDataUrl } from "$lib/lucide";

  let { selected = "", onpick }: { selected?: string; onpick: (name: string) => void } = $props();

  let query = $state("");
  const shown = $derived(searchIcons(query));
</script>

<!-- svelte-ignore a11y_autofocus -->
<input type="text" placeholder="🔍 Icon suchen …" bind:value={query} autofocus />
<div class="grid">
  {#each shown as name (name)}
    <button class:active={name === selected} onclick={() => onpick(name)} title={name}>
      <img src={svgDataUrl(lucideSvg(name, 24)!)} alt="" />
      <span>{name}</span>
    </button>
  {:else}
    <p class="hint">Keine Icons gefunden.</p>
  {/each}
</div>

<style>
  .grid {
    margin-top: 6px;
    max-height: 260px;
    overflow-y: auto;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(64px, 1fr));
    gap: 2px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 4px;
    background: var(--surface);
  }
  .grid button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    padding: 6px 2px 4px;
    border: none;
    background: none;
    min-width: 0;
  }
  .grid button:hover { background: var(--surface-2); }
  .grid button.active { background: var(--accent-grad); color: #fff; }
  img { width: 24px; height: 24px; }
  span {
    max-width: 100%;
    font-size: 9px;
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .active span { color: #fff; }
  .hint { grid-column: 1 / -1; margin: 6px; }
</style>
