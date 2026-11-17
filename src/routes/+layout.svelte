<script lang="ts">
  import "@fontsource-variable/inter";
  import "../app.css";
  import { saveSettings, settings } from "$lib/settings.svelte";

  let { children } = $props();

  // Thème et couleurs de l'échiquier : attributs de <html>, lus par app.css ;
  // vitesse des pièces : variable CSS lue par l'échiquier (Board.svelte).
  $effect(() => {
    const html = document.documentElement;
    html.dataset.theme = settings.theme;
    html.dataset.board = settings.boardColors;
    html.style.setProperty("--duration-piece", `${settings.pieceDuration}ms`);
  });

  // Préférences enregistrées à chaque modification (les autres fenêtres suivent,
  // voir settings.svelte.ts).
  $effect(() => {
    JSON.stringify(settings);
    saveSettings();
  });
</script>

{@render children()}
