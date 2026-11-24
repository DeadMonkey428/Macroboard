<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { appState } from "$lib/store";
  import Icon from "./Icon.svelte";

  const view = $derived.by(() => {
    const s = $appState;
    if (!s) return { cls: "wait", text: "Startet …" };
    switch (s.connection) {
      case "connected":
        return s.dirty ? { cls: "live", text: `Live · ${s.port}` } : { cls: "ok", text: `Gespeichert · ${s.port}` };
      case "too_old":
        return { cls: "is-bad", text: `Firmware zu alt (${s.port}) – unter Optionen aktualisieren` };
      case "lost":
        return { cls: "is-bad", text: "Verbindung verloren – suche …" };
      default:
        return { cls: "wait", text: "Suche MacroBoard …" };
    }
  });
</script>

<span class="pill {view.cls}" role="status" title={view.cls === "live" ? "Änderungen laufen, das Board speichert sie gleich" : ""}>
  <span class="dot"></span>{view.text}
</span>
{#if $appState?.connection !== "connected"}
  <button class="btn btn-sm" onclick={() => invoke("rescan")}><Icon name="refresh" />Neu suchen</button>
{/if}

<style>
  .live .dot { background: var(--warn); animation: pulse 1s ease-in-out infinite; }
  .wait .dot { background: var(--warn); animation: pulse 1.4s ease-in-out infinite; }
</style>
