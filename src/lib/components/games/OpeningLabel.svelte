<script lang="ts">
  // Nom d'ouverture suivi du code ECO entre parenthèses : « Défense sicilienne (B90) ».
  // Un code déduit des coups (absent du PGN) est en italique, le nom jamais.
  import type { GameHeader } from "$lib/chess/types";

  let { h }: { h: Pick<GameHeader, "eco" | "ecoDeduced" | "opening"> } = $props();
</script>

{#if h.opening}{h.opening}{/if}{#if h.opening && h.eco}{" "}{/if}{#if h.eco}<span
    class:deduced={h.ecoDeduced}>{h.opening ? `(${h.eco})` : h.eco}</span
  >{/if}

<style>
  .deduced {
    font-style: italic;
  }
</style>
