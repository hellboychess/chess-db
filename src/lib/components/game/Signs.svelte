<script lang="ts">
  // Texte de notation découpé (voir `Part` dans notation.ts) : les figurines et
  // signes de la police FigurineCB sont dessinés dans cette police (classe `cb`,
  // app.css), les autres signes portent leur sens en infobulle.
  import type { Part } from "$lib/chess/notation";

  let { parts }: { parts: Part[] } = $props();
</script>

{#each parts as p, i (i)}{#if p.diagram}<svg class="diagram-icon" viewBox="0 0 12 12" role="img" aria-label={p.title}><title>{p.title}</title><rect x="0.5" y="0.5" width="11" height="11" /><path d="M6 .5v11M.5 6h11" /><rect x="6" y="0.5" width="5.5" height="5.5" fill="currentColor" stroke="none" /><rect x="0.5" y="6" width="5.5" height="5.5" fill="currentColor" stroke="none" /></svg>{:else if p.cb}<span class="cb" title={p.title}>{p.text}</span>{:else if p.title}<span title={p.title}>{p.text}</span>{:else}{p.text}{/if}{/each}

<style>
  .diagram-icon {
    display: inline-block;
    width: 1em;
    height: 1em;
    margin: 0 2px;
    vertical-align: -0.15em;
    fill: none;
    stroke: currentColor;
    stroke-width: 0.8;
  }
</style>
