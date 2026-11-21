<script lang="ts">
  import "@fontsource-variable/inter";
  import "../app.css";
  import { saveSettings, settings } from "$lib/settings.svelte";
  import { locale } from "$lib/i18n/index.svelte";
  import { setLanguage } from "$lib/api";

  let { children } = $props();

  // Thème et couleurs de l'échiquier : attributs de <html>, lus par app.css ;
  // vitesse des pièces : variable CSS lue par l'échiquier (Board.svelte).
  $effect(() => {
    const html = document.documentElement;
    html.dataset.theme = settings.theme;
    html.dataset.board = settings.boardColors;
    html.style.setProperty("--duration-piece", `${settings.pieceDuration}ms`);
  });

  // Langue : attribut lang de la page (césure, lecteurs d'écran) et langue du Rust.
  // Les noms d'ouvertures suivent la langue de l'interface jusqu'à leur propre réglage (étape L4).
  $effect(() => {
    const lang = locale();
    document.documentElement.lang = lang;
    setLanguage(lang, lang).catch(() => {});
  });

  // Préférences enregistrées à chaque modification (les autres fenêtres suivent,
  // voir settings.svelte.ts).
  $effect(() => {
    JSON.stringify(settings);
    saveSettings();
  });
</script>

{@render children()}
