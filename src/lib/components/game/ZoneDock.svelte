<script lang="ts">
  // Un emplacement de zones de la fenêtre Partie (à gauche, à droite ou en bas) : ses groupes
  // d'onglets, séparés par des barres déplaçables. Une zone se déplace en faisant
  // glisser son onglet : sur la barre d'onglets d'un groupe ou au milieu de son
  // contenu, elle rejoint le groupe ; près d'un bord, elle forme un nouveau groupe
  // de ce côté. Le menu ⋯ fait de même au clavier.
  import type { Snippet } from "svelte";
  import Splitter from "$lib/components/ui/Splitter.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { MIN_GROUP, docks, isColumn, zoneIds, zoneTitles, type Dock, type DropTarget, type ZoneId, type Zones } from "$lib/game/zones.svelte";

  type Props = {
    zones: Zones;
    dock: Dock;
    /** Longueur de l'emplacement dans le sens où les groupes se suivent (hauteur à droite, largeur en bas), en px. */
    length: number;
    /** Contenu d'une zone. */
    content: Snippet<[ZoneId]>;
  };
  let { zones, dock, length, content }: Props = $props();

  const groups = $derived(zones.layout[dock]);
  const vertical = $derived(isColumn(dock));
  const SPLITTER = 1; // la barre déborde de 3 px de chaque côté : 1 px occupé

  /** Taille la plus grande du groupe `i` : les autres groupes gardent leur minimum. */
  function maxSize(i: number): number {
    const others = groups.slice(0, -1).reduce((sum, g, j) => (j === i ? sum : sum + g.size), 0);
    return Math.max(MIN_GROUP, length - others - MIN_GROUP - SPLITTER * (groups.length - 1));
  }

  // --- Glisser un onglet ---
  const THRESHOLD = 5;
  let press: { id: ZoneId; x: number; y: number } | null = null;
  let dragged = false;

  function tabDown(e: PointerEvent, id: ZoneId) {
    if (e.button !== 0) return;
    press = { id, x: e.clientX, y: e.clientY };
    dragged = false;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  /** Cible sous le pointeur : barre d'onglets, contenu d'un groupe, ou emplacement vide. */
  function targetAt(x: number, y: number): DropTarget | null {
    const el = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-drop]");
    if (!el) return null;
    const d = el.dataset.dock as Dock;
    const index = Number(el.dataset.index);
    if (el.dataset.drop === "tabs") return { kind: "join", zone: el.dataset.zone as ZoneId };
    if (el.dataset.drop === "empty") return { kind: "place", dock: d, index: 0 };
    const r = el.getBoundingClientRect();
    const f = isColumn(d) ? (y - r.top) / r.height : (x - r.left) / r.width;
    if (f < 0.3) return { kind: "place", dock: d, index };
    if (f > 0.7) return { kind: "place", dock: d, index: index + 1 };
    return { kind: "join", zone: el.dataset.zone as ZoneId };
  }

  function tabMove(e: PointerEvent) {
    if (!press) return;
    if (!dragged && Math.hypot(e.clientX - press.x, e.clientY - press.y) < THRESHOLD) return;
    dragged = true;
    zones.drag = { id: press.id, x: e.clientX, y: e.clientY, target: targetAt(e.clientX, e.clientY) };
  }

  function tabUp() {
    if (press && dragged) zones.drop();
    press = null;
  }

  function tabCancel() {
    press = null;
    zones.drag = null;
  }

  function tabClick(id: ZoneId) {
    if (dragged) {
      dragged = false;
      return;
    }
    zones.activate(id);
  }

  function tabKey(e: KeyboardEvent, i: number, id: ZoneId) {
    const tabs = groups[i].zones;
    const k = tabs.indexOf(id);
    const next = e.key === "ArrowRight" ? k + 1 : e.key === "ArrowLeft" ? k - 1 : null;
    if (next === null || next < 0 || next >= tabs.length) return;
    e.preventDefault();
    zones.activate(tabs[next]);
    const bar = (e.currentTarget as HTMLElement).parentElement;
    bar?.querySelectorAll<HTMLElement>("[role='tab']")[next]?.focus();
  }

  /** La cible visée dans ce groupe : avant, après, ou en onglet. */
  function highlight(i: number, active: ZoneId): "before" | "after" | "join" | null {
    const t = zones.drag?.target;
    if (!t) return null;
    if (t.kind === "join") return groups[i].zones.includes(t.zone) && t.zone === active ? "join" : null;
    if (t.dock !== dock) return null;
    if (t.index === i) return "before";
    if (t.index === i + 1 && i === groups.length - 1) return "after";
    return null;
  }

  // --- Menu ⋯ d'un groupe ---
  let menuFor = $state<number | null>(null);
  type Item = { label: string; run: () => void };
  function menuItems(i: number): Item[] {
    const g = groups[i];
    const id = g.active;
    const title = t(zoneTitles[id]);
    const items: Item[] = [];
    for (const other of docks) {
      if (other === dock) continue;
      const label =
        other === "left"
          ? t("engine.zone.placeLeft", { zone: title })
          : other === "right"
            ? t("engine.zone.placeRight", { zone: title })
            : t("engine.zone.placeBottom", { zone: title });
      items.push({ label, run: () => zones.place(id, other) });
    }
    if (g.zones.length > 1) items.push({ label: t("engine.zone.separate", { zone: title }), run: () => zones.place(id, dock, i + 1) });
    for (const z of zoneIds) {
      if (g.zones.includes(z) || !zones.visible(z)) continue;
      items.push({ label: t("engine.zone.joinWith", { zone: title, other: t(zoneTitles[z]) }), run: () => zones.join(id, z) });
    }
    if (i > 0) items.push({ label: vertical ? t("engine.zone.moveUp") : t("engine.zone.moveLeft"), run: () => moveGroup(i, -1) });
    if (i < groups.length - 1) items.push({ label: vertical ? t("engine.zone.moveDown") : t("engine.zone.moveRight"), run: () => moveGroup(i, 1) });
    items.push({ label: t("engine.zone.close", { zone: title }), run: () => zones.close(id) });
    return items;
  }

  function moveGroup(i: number, delta: number) {
    const list = zones.layout[dock];
    const [g] = list.splice(i, 1);
    list.splice(i + delta, 0, g);
  }

  function menuKey(e: KeyboardEvent) {
    const items = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>("[role='menuitem']")];
    const k = items.indexOf(document.activeElement as HTMLElement);
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closeMenu(true);
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      items[(k + (e.key === "ArrowDown" ? 1 : items.length - 1)) % items.length]?.focus();
    }
  }

  let menuButtons: HTMLButtonElement[] = $state([]);
  function closeMenu(refocus = false) {
    const i = menuFor;
    menuFor = null;
    if (refocus && i !== null) menuButtons[i]?.focus();
  }

  function focusFirst(node: HTMLElement) {
    node.querySelector<HTMLElement>("[role='menuitem']")?.focus();
  }
</script>

<svelte:window
  onpointerdown={(e) => {
    if (menuFor !== null && !(e.target as Element).closest?.(".zone-menu, .menu-button")) closeMenu();
  }}
/>

<div class="dock {dock}">
  {#each groups as g, i (i)}
    {@const last = i === groups.length - 1}
    {@const mark = highlight(i, g.active)}
    <section
      class="group"
      class:fill={last}
      style:height={vertical && !last ? `${g.size}px` : null}
      style:width={!vertical && !last ? `${g.size}px` : null}
      aria-label={t(zoneTitles[g.active])}
    >
      <div class="tabbar" data-drop="tabs" data-dock={dock} data-index={i} data-zone={g.active}>
        <div class="tabs" role="tablist" aria-label={t("engine.zone.tablist")}>
          {#each g.zones as z (z)}
            <button
              role="tab"
              class:active={z === g.active}
              class:dragging={zones.drag?.id === z}
              aria-selected={z === g.active}
              tabindex={z === g.active ? 0 : -1}
              title={t("engine.zone.tabTitle", { zone: t(zoneTitles[z]) })}
              onpointerdown={(e) => tabDown(e, z)}
              onpointermove={tabMove}
              onpointerup={tabUp}
              onpointercancel={tabCancel}
              onclick={() => tabClick(z)}
              onkeydown={(e) => tabKey(e, i, z)}>{t(zoneTitles[z])}</button
            >
          {/each}
        </div>
        <button
          class="icon menu-button"
          bind:this={menuButtons[i]}
          aria-label={t("engine.zone.menuButton")}
          title={t("engine.zone.menuButton")}
          aria-haspopup="menu"
          aria-expanded={menuFor === i}
          onclick={() => (menuFor = menuFor === i ? null : i)}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="3.5" cy="8" r="1.1" /><circle cx="8" cy="8" r="1.1" /><circle cx="12.5" cy="8" r="1.1" /></svg>
        </button>
        <button
          class="icon"
          aria-label={t("engine.zone.close", { zone: t(zoneTitles[g.active]) })}
          title={t("engine.zone.closeTitle", { zone: t(zoneTitles[g.active]) })}
          onclick={() => zones.close(g.active)}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4.5 4.5l7 7M11.5 4.5l-7 7" /></svg>
        </button>
        {#if menuFor === i}
          <!-- svelte-ignore a11y_interactive_supports_focus -->
          <div class="zone-menu" role="menu" tabindex="-1" onkeydown={menuKey} use:focusFirst>
            {#each menuItems(i) as item (item.label)}
              <button
                role="menuitem"
                onclick={() => {
                  closeMenu();
                  item.run();
                }}>{item.label}</button
              >
            {/each}
          </div>
        {/if}
      </div>
      <div class="body" role="tabpanel" data-drop="body" data-dock={dock} data-index={i} data-zone={g.active}>
        {@render content(g.active)}
        {#if mark}<div class="drop-mark {mark} {dock}" aria-hidden="true"></div>{/if}
      </div>
    </section>
    {#if !last}
      <Splitter
        orientation={vertical ? "horizontal" : "vertical"}
        bind:size={g.size}
        min={MIN_GROUP}
        max={maxSize(i)}
        defaultSize={300}
        label={t("engine.zone.size", { zone: t(zoneTitles[g.active]) })}
      />
    {/if}
  {/each}
</div>


<style>
  .dock {
    display: flex;
    width: 100%;
    height: 100%;
    min-width: 0;
    min-height: 0;
  }
  .dock.right,
  .dock.left {
    flex-direction: column;
  }
  .group {
    display: flex;
    flex: none;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .group.fill {
    flex: 1 1 0;
  }
  .tabbar {
    position: relative;
    display: flex;
    flex: none;
    align-items: flex-end;
    gap: var(--space-0-5);
    height: 28px;
    padding: 0 var(--space-1) 0 var(--space-1-5);
    border-bottom: 1px solid var(--border);
    background: var(--bg-app);
  }
  .tabs {
    display: flex;
    flex: 1;
    gap: var(--space-0-5);
    min-width: 0;
    overflow: hidden;
  }
  [role="tab"] {
    flex: none;
    height: 24px;
    margin-bottom: -1px;
    padding: 0 var(--space-2-5, 10px);
    border: 1px solid transparent;
    border-bottom: 0;
    border-radius: var(--radius-sm) var(--radius-sm) 0 0;
    background: none;
    color: var(--text-secondary);
    font-size: var(--text-xs);
    white-space: nowrap;
    cursor: grab;
    touch-action: none;
  }
  [role="tab"]:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
  }
  [role="tab"].active {
    border-color: var(--border);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-weight: var(--weight-medium);
  }
  [role="tab"].dragging {
    opacity: 0.5;
  }
  [role="tab"]:focus-visible,
  .icon:focus-visible,
  [role="menuitem"]:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .icon {
    display: inline-grid;
    place-items: center;
    flex: none;
    align-self: center;
    width: 22px;
    height: 22px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }
  .icon:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }
  .icon svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
  }
  .menu-button svg {
    fill: currentColor;
    stroke: none;
  }
  .zone-menu {
    position: absolute;
    top: 26px;
    right: 4px;
    z-index: 20;
    display: flex;
    flex-direction: column;
    min-width: 16rem;
    padding: var(--space-1);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    box-shadow: var(--shadow-md);
  }
  [role="menuitem"] {
    padding: var(--space-1) var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-primary);
    font-size: var(--text-sm);
    text-align: left;
    cursor: pointer;
  }
  [role="menuitem"]:hover,
  [role="menuitem"]:focus {
    background: var(--bg-hover);
  }
  .body {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    background: var(--bg-surface);
  }
  .drop-mark {
    position: absolute;
    z-index: 10;
    pointer-events: none;
    background: var(--accent);
  }
  .drop-mark.join {
    inset: 0;
    background: var(--accent-subtle);
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .drop-mark.before.right,
  .drop-mark.before.left {
    inset: 0 0 auto;
    height: 4px;
  }
  .drop-mark.after.right,
  .drop-mark.after.left {
    inset: auto 0 0;
    height: 4px;
  }
  .drop-mark.before.bottom {
    inset: 0 auto 0 0;
    width: 4px;
  }
  .drop-mark.after.bottom {
    inset: 0 0 0 auto;
    width: 4px;
  }
</style>
