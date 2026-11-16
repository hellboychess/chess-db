<script lang="ts">
  import "@fontsource-variable/inter";
  import "../app.css";
  import { saveSettings, settings } from "$lib/settings.svelte";

  let { children } = $props();

  // Thème et couleurs de l'échiquier : attributs de <html>, lus par app.css.
  $effect(() => {
    document.documentElement.dataset.theme = settings.theme;
    document.documentElement.dataset.board = settings.boardColors;
  });

  // Préférences enregistrées à chaque modification (les autres fenêtres suivent,
  // voir settings.svelte.ts).
  $effect(() => {
    JSON.stringify(settings);
    saveSettings();
  });
</script>

{@render children()}
