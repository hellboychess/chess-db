<script lang="ts">
  // Séparateur déplaçable entre deux panneaux. Il règle la taille (en px) d'un des
  // deux panneaux : glisser à la souris, flèches au clavier (Maj : par 50 px),
  // double-clic ou Entrée : taille par défaut.
  import { t } from "$lib/i18n/index.svelte";
  type Props = {
    /** `vertical` : barre verticale qui règle une largeur ; `horizontal` : une hauteur. */
    orientation: "vertical" | "horizontal";
    size: number;
    min: number;
    max: number;
    /** Taille rétablie au double-clic. */
    defaultSize: number;
    /** Le panneau réglé est après la barre (à droite ou en bas) : glisser vers lui le réduit. */
    after?: boolean;
    /** Variation de la taille pour 1 px de glissement (2 : panneau centré qui grandit des deux côtés). */
    scale?: number;
    label: string;
  };
  let { orientation, size = $bindable(), min, max, defaultSize, after = false, scale = 1, label }: Props = $props();

  const clamp = (v: number) => Math.round(Math.max(min, Math.min(Math.max(min, max), v)));
  const shown = $derived(clamp(size));

  let drag: { start: number; size: number } | null = null;
  let dragging = $state(false);
  const pos = (e: PointerEvent) => (orientation === "vertical" ? e.clientX : e.clientY);

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag = { start: pos(e), size: shown };
    dragging = true;
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    const delta = pos(e) - drag.start;
    size = clamp(drag.size + (after ? -delta : delta) * scale);
  }
  function up() {
    drag = null;
    dragging = false;
  }

  function key(e: KeyboardEvent) {
    const step = e.shiftKey ? 50 : 10;
    const grow = orientation === "vertical" ? (after ? "ArrowLeft" : "ArrowRight") : after ? "ArrowUp" : "ArrowDown";
    const shrink = orientation === "vertical" ? (after ? "ArrowRight" : "ArrowLeft") : after ? "ArrowDown" : "ArrowUp";
    const actions: Record<string, () => number> = {
      [grow]: () => shown + step,
      [shrink]: () => shown - step,
      Home: () => min,
      End: () => max,
      Enter: () => defaultSize,
    };
    const next = actions[e.key];
    if (next) {
      e.preventDefault();
      size = clamp(next());
    }
  }
</script>

<!-- Séparateur ARIA focusable (motif « window splitter ») : il est interactif. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="splitter {orientation}"
  class:dragging
  role="separator"
  aria-orientation={orientation}
  aria-label={label}
  aria-valuenow={shown}
  aria-valuemin={min}
  aria-valuemax={Math.max(min, max)}
  tabindex="0"
  title={t("menus.splitter.hint", { label })}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  ondblclick={() => (size = clamp(defaultSize))}
  onkeydown={key}
></div>

<style>
  /* Zone de saisie de 7 px, trait visible de 1 px au centre. */
  .splitter {
    position: relative;
    flex: none;
    z-index: 1;
    background: transparent;
    touch-action: none;
  }
  .splitter::after {
    content: "";
    position: absolute;
    background: var(--border);
    transition: background-color var(--duration-fast) var(--ease);
  }
  .vertical {
    width: 7px;
    margin: 0 -3px;
    cursor: col-resize;
  }
  .vertical::after {
    inset: 0 3px;
  }
  .horizontal {
    height: 7px;
    margin: -3px 0;
    cursor: row-resize;
  }
  .horizontal::after {
    inset: 3px 0;
  }
  .splitter:hover::after,
  .dragging::after {
    background: var(--accent);
  }
  .vertical:hover::after,
  .vertical.dragging::after {
    inset: 0 2px;
  }
  .horizontal:hover::after,
  .horizontal.dragging::after {
    inset: 2px 0;
  }
  .splitter:focus-visible {
    outline: none;
  }
  .splitter:focus-visible::after {
    background: var(--focus-ring);
  }
</style>
