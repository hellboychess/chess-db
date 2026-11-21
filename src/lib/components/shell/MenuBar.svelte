<script lang="ts" module>
  export type MenuItem =
    | {
        label: string;
        /** Raccourci affiché à droite (la touche elle-même est gérée par la fenêtre). */
        shortcut?: string;
        run: () => void;
        disabled?: boolean;
        /** Case à cocher (Affichage › Informations…). */
        checked?: boolean;
      }
    | "separator";
  export type Menu = {
    label: string;
    items: MenuItem[];
    /** Appelé à l'ouverture du menu (pour en rafraîchir le contenu). */
    onopen?: () => void;
  };
</script>

<script lang="ts">
  // Barre de menus façon application de bureau (motif ARIA « menubar ») :
  // clic ou F10 pour entrer, ← → d'un menu à l'autre, ↑ ↓ dans un menu,
  // Entrée pour choisir, Échap pour sortir. Survoler un titre pendant qu'un menu
  // est ouvert ouvre celui-ci.
  import { tick } from "svelte";
  import { t } from "$lib/i18n/index.svelte";

  let { menus }: { menus: Menu[] } = $props();

  const uid = $props.id();
  let openIndex = $state<number | null>(null);
  let bar: HTMLElement;
  /** Élément qui avait le focus avant l'entrée dans les menus, rendu à la sortie. */
  let returnFocus: HTMLElement | null = null;

  const titles = () => [...bar.querySelectorAll<HTMLElement>(":scope > li > [role='menuitem']")];
  const entries = (i: number) =>
    [...bar.querySelectorAll<HTMLElement>(`#${uid}-m${i} [role^='menuitem']:not([aria-disabled='true'])`)];

  function remember() {
    const active = document.activeElement as HTMLElement | null;
    if (active && !bar.contains(active)) returnFocus = active;
  }

  async function openMenu(i: number, focus: "first" | "last" | "title" = "title") {
    remember();
    openIndex = (i + menus.length) % menus.length;
    menus[openIndex].onopen?.();
    await tick();
    if (focus === "title") titles()[openIndex]?.focus();
    else {
      const items = entries(openIndex);
      (focus === "first" ? items[0] : items.at(-1))?.focus();
    }
  }

  function close(restore = true) {
    openIndex = null;
    if (restore) {
      returnFocus?.focus();
      returnFocus = null;
    }
  }

  /** Entrée au clavier : F10 ou Alt+lettre (depuis la fenêtre). */
  export function focusMenu(i = 0) {
    remember();
    openIndex = null;
    titles()[i]?.focus();
  }
  /** Alt+lettre : ouvre le menu dont le titre commence par cette lettre. */
  export function openByLetter(letter: string): boolean {
    const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
    const i = menus.findIndex((m) => fold(m.label).startsWith(fold(letter)));
    if (i < 0) return false;
    openMenu(i, "first");
    return true;
  }

  function choose(item: MenuItem) {
    if (item === "separator" || item.disabled) return;
    close();
    // Après fermeture : l'action peut ouvrir une boîte de dialogue ou déplacer le focus.
    tick().then(item.run);
  }

  function onTitleKey(e: KeyboardEvent, i: number) {
    const actions: Record<string, () => void> = {
      ArrowRight: () => (openIndex === null ? titles()[(i + 1) % menus.length]?.focus() : openMenu(i + 1, "first")),
      ArrowLeft: () =>
        openIndex === null ? titles()[(i - 1 + menus.length) % menus.length]?.focus() : openMenu(i - 1, "first"),
      ArrowDown: () => openMenu(i, "first"),
      ArrowUp: () => openMenu(i, "last"),
      Enter: () => openMenu(i, "first"),
      " ": () => openMenu(i, "first"),
      Escape: () => close(),
    };
    const action = actions[e.key];
    if (action) {
      e.preventDefault();
      e.stopPropagation();
      action();
    }
  }

  function onItemKey(e: KeyboardEvent, i: number, item: MenuItem) {
    const items = entries(i);
    const k = items.indexOf(e.currentTarget as HTMLElement);
    const actions: Record<string, () => void> = {
      ArrowDown: () => items[(k + 1) % items.length]?.focus(),
      ArrowUp: () => items[(k - 1 + items.length) % items.length]?.focus(),
      Home: () => items[0]?.focus(),
      End: () => items.at(-1)?.focus(),
      ArrowRight: () => openMenu(i + 1, "first"),
      ArrowLeft: () => openMenu(i - 1, "first"),
      Escape: () => {
        openIndex = null;
        titles()[i]?.focus();
      },
      Tab: () => close(),
      Enter: () => choose(item),
      " ": () => choose(item),
    };
    const action = actions[e.key];
    if (action) {
      e.preventDefault();
      e.stopPropagation();
      action();
    }
  }

  // Clic hors des menus : fermeture, sans voler le focus à ce qui a été cliqué.
  function onWindowPointer(e: PointerEvent) {
    if (openIndex !== null && !bar.contains(e.target as Node)) close(false);
  }
</script>

<svelte:window onpointerdown={onWindowPointer} onblur={() => close(false)} />

<ul class="menubar" role="menubar" aria-label={t("menus.bar.label")} bind:this={bar}>
  {#each menus as menu, i (menu.label)}
    <li role="none">
      <button
        role="menuitem"
        class="title"
        class:open={openIndex === i}
        aria-haspopup="menu"
        aria-expanded={openIndex === i}
        aria-controls="{uid}-m{i}"
        tabindex={i === 0 ? 0 : -1}
        onclick={() => (openIndex === i ? close() : openMenu(i))}
        onpointerenter={() => openIndex !== null && openIndex !== i && openMenu(i)}
        onkeydown={(e) => onTitleKey(e, i)}
      >
        {menu.label}
      </button>
      {#if openIndex === i}
        <ul class="menu" role="menu" id="{uid}-m{i}" aria-label={menu.label}>
          {#each menu.items as item, j (j)}
            {#if item === "separator"}
              <li role="separator" class="sep"></li>
            {:else}
              <li role="none">
                <button
                  role={item.checked === undefined ? "menuitem" : "menuitemcheckbox"}
                  aria-checked={item.checked}
                  aria-disabled={item.disabled || undefined}
                  class="item"
                  tabindex="-1"
                  onclick={() => choose(item)}
                  onkeydown={(e) => onItemKey(e, i, item)}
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
              </li>
            {/if}
          {/each}
        </ul>
      {/if}
    </li>
  {/each}
</ul>

<style>
  .menubar {
    display: flex;
    align-items: center;
    gap: 1px;
    margin: 0;
    padding: 0 var(--space-1);
    list-style: none;
  }
  .menubar > li {
    position: relative;
  }
  .title {
    height: 24px;
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-primary);
    font-size: var(--text-sm);
    cursor: default;
  }
  .title:hover,
  .title.open {
    background: var(--bg-hover);
  }
  .title:focus-visible {
    outline-offset: -2px;
  }

  .menu {
    position: absolute;
    top: calc(100% + 2px);
    left: 0;
    z-index: var(--z-dropdown);
    /* Le menu s'élargit pour que chaque libellé tienne sur une ligne. */
    width: max-content;
    min-width: 16rem;
    max-width: calc(100vw - 16px);
    margin: 0;
    padding: var(--space-1);
    list-style: none;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    box-shadow: var(--shadow-md);
  }
  .item {
    display: grid;
    grid-template-columns: 16px 1fr auto;
    white-space: nowrap;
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
  .item[aria-disabled="true"] {
    color: var(--text-disabled);
  }
  .item[aria-disabled="true"] .shortcut {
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
    margin: var(--space-1) var(--space-1);
    background: var(--border-subtle);
  }
</style>
