<script lang="ts">
  import { GLYPHS } from "$lib/glyphs";
  let { name, size }: { name: string; size?: number } = $props();
</script>

<svg class="ico" viewBox="0 0 24 24" aria-hidden="true" style={size ? `width:${size}px;height:${size}px` : undefined}>
  {@html GLYPHS[name] ?? GLYPHS.none}
</svg>
