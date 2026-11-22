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
  // Les noms d'ouvertures ont leur propre réglage (voir i18n/openings.svelte.ts).
  $effect(() => {
    const lang = locale();
    document.documentElement.lang = lang;
    setLanguage(lang).catch(() => {});
  });

  // Préférences enregistrées à chaque modification (les autres fenêtres suivent,
  // voir settings.svelte.ts).
  $effect(() => {
    JSON.stringify(settings);
    saveSettings();
  });

  const TEXT_INPUTS = new Set(["text", "search", "number", "email", "url", "password", "tel"]);

  /**
   * Clic droit : jamais le menu du navigateur (Retour, Actualiser, Imprimer…). Une zone
   * qui a son propre menu l'ouvre (et annule l'évènement avant d'arriver ici) ; ailleurs,
   * rien. Seuls les champs de saisie gardent le menu Couper / Copier / Coller de Windows.
   * En développement, Maj+clic droit garde le menu du navigateur (Inspecter).
   */
  function oncontextmenu(e: MouseEvent) {
    if (e.defaultPrevented || (import.meta.env.DEV && e.shiftKey)) return;
    const el = e.target instanceof Element ? e.target : null;
    const editable =
      !!el?.closest("textarea, [contenteditable]:not([contenteditable='false'])") ||
      (el instanceof HTMLInputElement && TEXT_INPUTS.has(el.type));
    if (!editable) e.preventDefault();
  }
</script>

<svelte:window {oncontextmenu} />

{@render children()}
