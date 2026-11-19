<script lang="ts">
  // Bouton d'une barre d'outils (classe `.tool` d'app.css) : icône, libellé et
  // infobulle « Libellé (raccourci) ». Le libellé est montré à côté de l'icône
  // (`text` : toujours ; `wide` : seulement si la barre est assez large, voir la
  // requête de conteneur `.toolbar` d'app.css) ou seulement dans l'infobulle.
  import { icons, type IconName } from "./icons";

  type Props = {
    icon?: IconName;
    label: string;
    /** Infobulle plus longue que le libellé (sans le raccourci). */
    title?: string;
    shortcut?: string;
    /** Libellé visible : `true` toujours, `"wide"` si la barre est large, `false` jamais. */
    text?: boolean | "wide";
    /** Libellé visible plus court que `label` (qui reste le nom lu et l'infobulle). */
    short?: string;
    disabled?: boolean;
    /** Interrupteur : bouton enfoncé. */
    pressed?: boolean;
    onclick: (e: MouseEvent) => void;
  };
  let { icon, label, title, shortcut, text = false, short, disabled = false, pressed, onclick }: Props = $props();

  const tip = $derived(`${title ?? label}${shortcut ? ` (${shortcut})` : ""}`);
</script>

<button
  type="button"
  class="tool"
  class:labelled={text !== false || !icon}
  class:wide={text === "wide" && !!icon}
  {disabled}
  aria-label={label}
  aria-pressed={pressed}
  title={tip}
  {onclick}
>
  {#if icon}<svg viewBox="0 0 16 16" aria-hidden="true">{@html icons[icon]}</svg>{/if}
  {#if text !== false || !icon}<span class="tool-label">{short ?? label}</span>{/if}
</button>
