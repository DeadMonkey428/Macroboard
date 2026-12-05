<script lang="ts">
  // Editor unter dem Board: Kopf mit Taste + Reiter, links die drei Gesten, rechts die Aktion. Reiter „Licht“ = LedPanel.
  import { appState, current, keyLayout, view } from "$lib/store";
  import { entryAt, slotId, type Gesture } from "$lib/keymap";
  import { keyFace, keyGlyph } from "$lib/labels";
  import type { Action, PlainEntry } from "$lib/store";
  import KeyEditor from "./KeyEditor.svelte";
  import LedPanel from "./LedPanel.svelte";
  import Icon from "./Icon.svelte";

  let { index, onselect, onopensounds, openLight = false, onLightOpened }: {
    index: number; onselect: (i: number) => void; onopensounds?: () => void; openLight?: boolean; onLightOpened?: () => void;
  } = $props();
  let tab: "key" | "light" = $state("key");
  $effect(() => {
    if (openLight) {
      tab = "light";
      onLightOpened?.();
    }
  });
  const v8 = $derived(($appState?.proto ?? 0) >= 8);
  const led = $derived($appState?.config?.leds.colors[index] ?? [0, 0, 0]);
  const actions = $derived($current.profile ? $current.profile.actions.keys : ($appState?.actions.keys ?? {}));
  const GESTURES: [Gesture, string][] = [["tap", "Tippen"], ["hold", "Halten"], ["double", "Doppelt"]];

  function typeName(e: PlainEntry, a?: Action): string {
    if (e.type === "combo") return "Kombination";
    if (e.type === "consumer") return e.code === 402 ? "Programm" : "Medien";
    if (e.type === "layer") return "Ebene 2";
    if (e.type === "host") return ({ sound: "Sound", mic: "Medien", macro: "Makro", text: "Text", web: "Webseite", system: "System", toggle: "Umschalten" } as Record<string, string>)[a?.kind ?? ""] ?? "Programm";
    return "Antippen zum Belegen";
  }
</script>

<div class="insp-h">
  <span class="kc">{index + 1}<i style="background: rgb({led[0]} {led[1]} {led[2]})"></i></span>
  <div style="flex:1;min-width:0">
    <div class="insp-title">Taste {index + 1}</div>
    <div class="ctx-sub">{$current.profile?.name ?? "Standard"}{v8 ? ` · Ebene ${$current.layer + 1}` : ""}</div>
  </div>
  <div class="seg" role="tablist" aria-label="Bereich">
    <button role="tab" class:is-on={tab === "key"} aria-selected={tab === "key"} onclick={() => (tab = "key")}>Belegung</button>
    <button role="tab" class:is-on={tab === "light"} aria-selected={tab === "light"} onclick={() => (tab = "light")}>Licht</button>
  </div>
</div>

<div class="side-scroll">
  {#if tab === "key"}
    <div class:dock-split={v8}>
      {#if v8}
        <div class="slots dock-l" role="group" aria-label="Gesten dieser Taste">
          {#each GESTURES as [g, name]}
            {@const e = entryAt($current.map, index, $current.layer, g)}
            {@const a = actions[slotId(index, $current.layer, g)]}
            <button class="slot" class:is-on={$current.gesture === g} class:is-empty={e.type === "none"} aria-pressed={$current.gesture === g}
              onclick={() => view.update((v) => ({ ...v, gesture: g }))}>
              <span class="slot-g">{name}</span>
              <span class="slot-ico"><Icon name={e.type === "none" ? "plus" : keyGlyph(e, a)} /></span>
              <span style="min-width:0">
                <span class="slot-v" style="display:block">{e.type === "none" ? "Nicht belegt" : keyFace(e, a, $keyLayout).text}</span>
                <span class="slot-t">{typeName(e, a)}</span>
              </span>
              <span class="chevr"><Icon name="chev" /></span>
            </button>
          {/each}
          <p class="hint">Halten: ab 0,4 s gedrückt. Doppelt: zweimal innerhalb 0,25 s.</p>
        </div>
      {/if}
      <KeyEditor {index} {onopensounds} />
    </div>
  {:else}
    <LedPanel {index} {onselect} />
  {/if}
</div>

<style>
  .slot .chevr { display: grid; }
</style>
