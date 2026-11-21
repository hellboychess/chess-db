<script lang="ts" module>
  import type { MenuItem } from "$lib/components/shell/MenuBar.svelte";

  /** Bouton d'une rangée de symboles (signes d'annotation). */
  export type PaletteButton = {
    text: string;
    title: string;
    /** Signe déjà posé : bouton enfoncé. */
    active?: boolean;
    /** Classe de couleur (appréciations du coup). */
    cls?: string;
    /** À dessiner avec la police FigurineCB. */
    cb?: boolean;
    run: () => void;
  };
  /** Entrée du menu : commande, séparateur ou rangée de symboles. */
  export type ContextEntry = MenuItem | { palette: PaletteButton[]; label: string; keepOpen?: boolean };
</script>

<script lang="ts">
  // Menu contextuel (clic droit, touche Menu ou Maj+F10), même apparence que les
  // menus de la barre. ↑ ↓ d'une ligne à l'autre, ← → dans une rangée de symboles,
  // Entrée pour choisir, Échap ou un clic ailleurs pour fermer.
  import { tick } from "svelte";
  import { t } from "$lib/i18n/index.svelte";

  type Props = {
    entries: ContextEntry[];
    /** Position du clic, en pixels dans la fenêtre. */
    x: number;
    y: number;
    label?: string;
    onclose: () => void;
  };
  let { entries, x, y, label, onclose }: Props = $props();

  let menu: HTMLElement;
  let left = $state(0);
  let top = $state(0);
  const returnFocus = document.activeElement as HTMLElement | null;

  // Placé au clic, puis ramené dans la fenêtre s'il déborde (à gauche ou au-dessus du clic).
  $effect(() => {
    left = x;
    top = y;
    tick().then(() => {
      const r = menu.getBoundingClientRect();
      if (r.right > window.innerWidth - 4) left = Math.max(4, x - r.width);
      if (r.bottom > window.innerHeight - 4) top = Math.max(4, window.innerHeight - r.height - 4);
      rows()[0]?.[0]?.focus();
    });
  });

  /** Lignes du menu, chacune avec ses éléments actifs (une commande, ou les boutons d'une rangée). */
  const rows = () =>
    [...menu.querySelectorAll<HTMLElement>("[data-row]")]
      .map((row) => [...row.querySelectorAll<HTMLElement>("button:not([aria-disabled='true'])")])
      .filter((r) => r.length);

  function close(restore = true) {
    onclose();
    if (restore) returnFocus?.focus?.();
  }

  function choose(run: () => void, keepOpen = false) {
    if (keepOpen) return run();
    close();
    tick().then(run);
  }

  function onkeydown(e: KeyboardEvent) {
    const all = rows();
    const target = e.target as HTMLElement;
    const r = all.findIndex((row) => row.includes(target));
    const c = r >= 0 ? all[r].indexOf(target) : -1;
    const focusRow = (i: number) => all[(i + all.length) % all.length]?.[0]?.focus();
    const actions: Record<string, () => void> = {
      ArrowDown: () => focusRow(r + 1),
      ArrowUp: () => focusRow(r - 1),
      ArrowRight: () => r >= 0 && all[r][(c + 1) % all[r].length].focus(),
      ArrowLeft: () => r >= 0 && all[r][(c - 1 + all[r].length) % all[r].length].focus(),
      Home: () => focusRow(0),
      End: () => focusRow(all.length - 1),
      Escape: () => close(),
      Tab: () => close(),
    };
    const action = actions[e.key];
    if (action) {
      e.preventDefault();
      e.stopPropagation();
      action();
    } else if (e.key !== "Enter" && e.key !== " ") {
      // Les autres touches ne doivent pas atteindre la fenêtre (← → déplaceraient la partie).
      e.stopPropagation();
    }
  }

  function onWindowPointer(e: PointerEvent) {
    if (!menu.contains(e.target as Node)) close(false);
  }
</script>

<svelte:window onpointerdown={onWindowPointer} onblur={() => close(false)} onresize={() => close(false)} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="context-menu"
  role="menu"
  aria-label={label ?? t("menus.context.defaultLabel")}
  tabindex="-1"
  bind:this={menu}
  style:left="{left}px"
  style:top="{top}px"
  {onkeydown}
  oncontextmenu={(e) => e.preventDefault()}
>
  {#each entries as entry, i (i)}
    {#if entry === "separator"}
      <div role="separator" class="sep"></div>
    {:else if "palette" in entry}
      <div class="palette" role="group" aria-label={entry.label} data-row>
        {#each entry.palette as b, j (j)}
          <button
            role="menuitemcheckbox"
            aria-checked={!!b.active}
            class="sym {b.cls ?? ''}"
            class:active={b.active}
            class:cb={b.cb}
            title={b.title}
            tabindex="-1"
            onclick={() => choose(b.run, entry.keepOpen)}
            onpointerenter={(e) => e.currentTarget.focus()}>{b.text}</button
          >
        {/each}
      </div>
    {:else}
      {@const item = entry}
      <div role="none" data-row>
        <button
          role={item.checked === undefined ? "menuitem" : "menuitemcheckbox"}
          aria-checked={item.checked}
          aria-disabled={item.disabled || undefined}
          class="item"
          tabindex="-1"
          onclick={() => !item.disabled && choose(item.run)}
          onpointerenter={(e) => !item.disabled && e.currentTarget.focus()}
        >
          <span class="mark" aria-hidden="true">
            {#if item.checked}
              <svg viewBox="0 0 12 12"><path d="M2.5 6.5 5 9l4.5-6" /></svg>
            {/if}
          </span>
          <span class="label">{item.label}</span>
          {#if item.shortcut}<span class="shortcut">{item.shortcut}</span>{/if}
        </button>
      </div>
    {/if}
  {/each}
</div>

<style>
  .context-menu {
    position: fixed;
    z-index: var(--z-dropdown);
    width: max-content;
    min-width: 15rem;
    max-width: calc(100vw - 8px);
    max-height: calc(100vh - 8px);
    overflow-y: auto;
    padding: var(--space-1);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    box-shadow: var(--shadow-md);
    outline: none;
  }
  .item {
    display: grid;
    grid-template-columns: 16px 1fr auto;
    align-items: center;
    gap: var(--space-2);
    width: 100%;
    height: 26px;
    padding: 0 var(--space-2) 0 var(--space-1);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-primary);
    font-size: var(--text-sm);
    text-align: left;
    white-space: nowrap;
    cursor: default;
  }
  .item:focus {
    outline: none;
    background: var(--accent-solid);
    color: var(--text-on-accent);
  }
  .item:focus .shortcut {
    color: inherit;
  }
  .item[aria-disabled="true"],
  .item[aria-disabled="true"] .shortcut {
    background: none;
    color: var(--text-disabled);
  }
  .mark svg {
    display: block;
    width: 12px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .shortcut {
    padding-left: var(--space-6);
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .sep {
    height: 1px;
    margin: var(--space-1);
    background: var(--border-subtle);
  }

  /* Rangée de symboles : petits boutons carrés, enfoncés quand le signe est posé. */
  .palette {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    padding: 2px var(--space-1);
  }
  .sym {
    min-width: 28px;
    height: 26px;
    padding: 0 var(--space-1);
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-primary);
    font-family: "Segoe UI Symbol", var(--font-sans);
    font-size: var(--text-md);
    font-weight: var(--weight-bold);
    cursor: default;
  }
  .sym.cb {
    font-family: "FigurineCB AriesSP", "Segoe UI Symbol", var(--font-sans);
    font-weight: var(--weight-regular);
  }
  .sym:hover,
  .sym:focus {
    outline: none;
    background: var(--bg-hover);
    border-color: var(--border-strong);
  }
  .sym.active {
    background: var(--bg-selected);
    border-color: var(--accent);
  }
  .nag-good { color: var(--nag-good); }
  .nag-mistake { color: var(--nag-mistake); }
  .nag-brilliant { color: var(--nag-brilliant); }
  .nag-blunder { color: var(--nag-blunder); }
  .nag-interesting { color: var(--nag-interesting); }
  .nag-dubious { color: var(--nag-dubious); }
</style>
