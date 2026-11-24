<script lang="ts">
  import { lucideSvg, searchIcons, svgDataUrl } from "$lib/lucide";

  let { selected = "", onpick }: { selected?: string; onpick: (name: string) => void } = $props();

  let query = $state("");
  const shown = $derived(searchIcons(query));
</script>

<!-- svelte-ignore a11y_autofocus -->
<input class="input" style="width:100%" aria-label="Icon suchen" placeholder="Icon suchen …" bind:value={query} autofocus />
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
    background: var(--oled-bg); /* Icons sind weiß wie auf dem Display */
  }
  .grid button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    padding: 6px 2px 4px;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    min-width: 0;
  }
  .grid button:hover { background: rgba(255, 255, 255, 0.1); }
  .grid button.active { background: var(--accent-grad); color: var(--on-accent); }
  img { width: 24px; height: 24px; }
  span {
    max-width: 100%;
    font-size: 9px;
    color: #a1a1aa;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .active span { color: var(--on-accent); }
  .hint { grid-column: 1 / -1; margin: 6px; }
</style>
