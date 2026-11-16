<script lang="ts">
  import "@fontsource-variable/inter";
  import "../app.css";
  import { saveSettings, settings } from "$lib/settings.svelte";
  import { layout, saveLayout } from "$lib/layout.svelte";

  let { children } = $props();

  // Thème et couleurs de l'échiquier : attributs de <html>, lus par app.css.
  $effect(() => {
    document.documentElement.dataset.theme = settings.theme;
    document.documentElement.dataset.board = settings.boardColors;
  });

  // Préférences et disposition enregistrées à chaque modification.
  $effect(() => {
    JSON.stringify(settings);
    saveSettings();
  });
  $effect(() => {
    JSON.stringify(layout);
    saveLayout();
  });
</script>

{@render children()}
