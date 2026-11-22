<script lang="ts">
  // Nom d'ouverture suivi du code ECO entre parenthèses : « Défense sicilienne (B90) ».
  // Un code déduit des coups (absent du PGN) est en italique, le nom jamais.
  import type { GameHeader } from "$lib/chess/types";
  import { openingName } from "$lib/i18n/openings.svelte";

  let { h }: { h: Pick<GameHeader, "eco" | "ecoDeduced" | "opening"> } = $props();
  // Nom dans la langue des noms d'ouvertures (réactif : suit le réglage et le chargement).
  const name = $derived(h.opening ? openingName(h.opening) : "");
</script>

{#if name}{name}{/if}{#if name && h.eco}{" "}{/if}{#if h.eco}<span
    class:deduced={h.ecoDeduced}>{name ? `(${h.eco})` : h.eco}</span
  >{/if}

<style>
  .deduced {
    font-style: italic;
  }
</style>
