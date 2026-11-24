<script lang="ts">
  // Einrichtungs-Assistent: erscheint über dem Board, solange kein Board gefunden wird.
  import { invoke } from "@tauri-apps/api/core";
  import Icon from "./Icon.svelte";

  let { onfirmware, onskip }: { onfirmware: () => void; onskip: () => void } = $props();
  let ports: { name: string; desc: string; pico: boolean }[] = $state([]);
  let scanning = $state(false);

  async function load() {
    ports = await invoke<typeof ports>("list_ports").catch(() => []);
  }
  async function scan() {
    scanning = true;
    invoke("rescan");
    await new Promise((r) => setTimeout(r, 2000));
    await load();
    scanning = false;
  }
  $effect(() => {
    load();
    const t = setInterval(load, 3000); // neu eingesteckt? Liste aktuell halten
    return () => clearInterval(t);
  });
  const pico = $derived(ports.find((p) => p.pico));
</script>

<div class="setup">
  <div class="setup-card" role="dialog" aria-labelledby="setup-t">
    <div class="row" style="gap:14px">
      <span class="done-ico" style="background:var(--panel);color:var(--accent)"><Icon name="usb" /></span>
      <div><div id="setup-t" class="ctx-title">Board anschließen</div><div class="ctx-sub">MacroBoard wartet auf dein Board.</div></div>
    </div>
    <ol class="steps">
      <li class:is-now={!pico}><span class="n">1</span><span>Per USB anschließen<small>Direkt am PC, nicht über einen Hub ohne eigenes Netzteil.</small></span></li>
      <li><span class="n">2</span><span>Wird nicht erkannt?<small>Anderes Kabel probieren – reine Ladekabel übertragen keine Daten.</small></span></li>
      <li class:is-now={!!pico}><span class="n">3</span><span>Immer noch nichts?<small>Taste 1 halten und einstecken. Pulsieren die LEDs gelb, die Firmware neu aufspielen.</small></span></li>
    </ol>
    <div class="ports" aria-live="polite">
      {#if scanning}
        <span>Suche nach Boards …</span>
      {:else if !ports.length}
        <span>Keine seriellen Geräte gefunden.</span>
      {:else}
        {#each ports as p}<span>{p.name} · {p.desc}{p.pico ? " – antwortet nicht als MacroBoard" : ""}</span>{/each}
      {/if}
    </div>
    {#if pico}<div class="warn-line"><Icon name="warn" />Auf {pico.name} steckt ein Pico ohne passende Firmware – aufspielen hilft.</div>{/if}
    <div class="row wrap">
      <button class="btn btn-primary" onclick={scan} disabled={scanning}><Icon name="refresh" />{scanning ? "Suche …" : "Neu suchen"}</button>
      <button class="btn" onclick={onfirmware}><Icon name="upload" />Firmware aufspielen</button>
      <button class="btn btn-ghost" style="margin-left:auto" onclick={onskip}>Ohne Board weiter</button>
    </div>
  </div>
</div>
