<script lang="ts">
  // Texte de notation découpé (voir `Part` dans notation.ts) : les figurines et
  // signes de la police FigurineCB sont dessinés dans cette police (classe `cb`,
  // app.css), les autres signes portent leur sens en infobulle.
  import type { Part } from "$lib/chess/notation";

  let { parts }: { parts: Part[] } = $props();
</script>

{#each parts as p, i (i)}{#if p.cb}<span class="cb" title={p.title}>{p.text}</span>{:else if p.title}<span title={p.title}>{p.text}</span>{:else}{p.text}{/if}{/each}
