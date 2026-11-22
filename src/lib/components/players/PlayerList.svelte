<script lang="ts">
  // Liste des joueurs d'une base : nom, nombre de parties, Elo le plus haut,
  // première et dernière année. Triable par colonne, filtrable par nom.
  // Virtualisée comme la liste des parties : seules les lignes visibles existent,
  // chargées par blocs de 200 au fil du défilement.
  import { untrack } from "svelte";
  import { getPlayers } from "$lib/api";
  import type { PlayerQuery, PlayerRow, PlayerSortKey } from "$lib/chess/types";
  import { fmt, t, type PlainKey } from "$lib/i18n/index.svelte";

  type Props = {
    base: string;
    /** Hauteur d'une ligne, en px (densité choisie dans les Paramètres). */
    rowHeight?: number;
    /** Joueur sélectionné (clic, flèches). */
    onselect?: (player: PlayerRow) => void;
    /** Entrée ou double-clic sur un joueur. */
    onopen?: (player: PlayerRow) => void;
    /** Clic droit ou touche Menu sur un joueur (il est d'abord sélectionné). */
    onmenu?: (x: number, y: number, player: PlayerRow) => void;
  };
  let { base, rowHeight = 22, onselect, onopen, onmenu }: Props = $props();

  const uid = $props.id();
  const BLOCK = 200;
  const MAX_BLOCKS = 40;
  const DEBOUNCE_MS = 180;

  /** `label` et `title` sont des clés de catalogue, traduites à l'affichage. */
  type Column = { key: PlayerSortKey; label: PlainKey; title: PlainKey; end?: boolean; descFirst?: boolean };
  const columns: Column[] = [
    { key: "name", label: "lists.players.column.name", title: "lists.players.column.name.title" },
    { key: "games", label: "lists.players.column.games", title: "lists.players.column.games.title", end: true, descFirst: true },
    { key: "maxElo", label: "lists.players.column.maxElo", title: "lists.players.column.maxElo.title", end: true, descFirst: true },
    { key: "firstYear", label: "lists.players.column.firstYear", title: "lists.players.column.firstYear.title", end: true },
    { key: "lastYear", label: "lists.players.column.lastYear", title: "lists.players.column.lastYear.title", end: true, descFirst: true },
  ];

  let query = $state<PlayerQuery>({ name: "", sort: "name", descending: false });
  let applied = $state<PlayerQuery>(untrack(() => ({ ...query })));
  let total = $state<number | null>(null);
  let generation = 0;
  $effect(() => {
    const next = { ...query };
    const textChanged = next.name !== untrack(() => applied.name);
    const t = setTimeout(() => reset(next), textChanged ? DEBOUNCE_MS : 0);
    return () => clearTimeout(t);
  });

  let blocks = $state.raw(new Map<number, PlayerRow[]>());
  const inflight = new Map<number, Promise<void>>();
  let error = $state("");

  function reset(next: PlayerQuery) {
    if (JSON.stringify(next) === JSON.stringify(applied)) return;
    generation++;
    applied = next;
    blocks = new Map();
    inflight.clear();
    error = "";
    total = null;
    selected = 0;
    setOffset(0);
  }

  function load(b: number): Promise<void> {
    if (blocks.has(b)) return Promise.resolve();
    const pending = inflight.get(b);
    if (pending) return pending;
    const promise = fetchBlock(b);
    inflight.set(b, promise);
    return promise;
  }

  async function fetchBlock(b: number) {
    const gen = generation;
    try {
      const page = await getPlayers(base, applied, b * BLOCK, BLOCK);
      if (gen !== generation) return;
      total = page.total;
      const next = new Map(blocks).set(b, page.players);
      if (next.size > MAX_BLOCKS) {
        const here = Math.floor(first / BLOCK);
        const far = [...next.keys()].sort((x, y) => Math.abs(y - here) - Math.abs(x - here));
        for (const k of far.slice(0, next.size - MAX_BLOCKS)) next.delete(k);
      }
      blocks = next;
    } catch (e) {
      if (gen === generation) error = String(e);
    } finally {
      if (gen === generation) inflight.delete(b);
    }
  }

  let attempt = $state(0);
  /** Recharge la liste (après un import : la base a changé). */
  export function refresh() {
    generation++;
    blocks = new Map();
    inflight.clear();
    error = "";
    attempt++;
  }

  const row = (i: number): PlayerRow | undefined => blocks.get(Math.floor(i / BLOCK))?.[i % BLOCK];

  // --- Géométrie et défilement ---
  let grid: HTMLDivElement;
  let scroller: HTMLDivElement;
  let filterInput: HTMLInputElement;
  let viewH = $state(0);
  let offsetY = $state(0);
  const count = $derived(total ?? 0);
  const maxOffset = $derived(Math.max(0, count * rowHeight - viewH));
  const first = $derived(Math.floor(offsetY / rowHeight));
  const last = $derived(Math.min(count, Math.ceil((offsetY + viewH) / rowHeight)));
  const visible = $derived(Array.from({ length: Math.max(0, last - first) }, (_, k) => first + k));

  function setOffset(o: number) {
    offsetY = Math.max(0, Math.min(maxOffset, o));
    if (scroller && Math.abs(scroller.scrollTop - offsetY) > 1) scroller.scrollTop = offsetY;
  }

  $effect(() => {
    void attempt;
    if (total === null) {
      void applied;
      load(0);
      return;
    }
    const from = Math.floor(Math.max(0, first - BLOCK / 2) / BLOCK);
    const to = Math.floor(Math.min(count - 1, last + BLOCK / 2) / BLOCK);
    for (let b = from; b <= to; b++) load(b);
  });

  // --- Sélection et clavier ---
  let selected = $state(0);
  const selectedRow = $derived(row(selected));
  $effect(() => {
    const p = selectedRow;
    if (p) untrack(() => onselect?.(p));
  });

  function select(i: number) {
    if (count === 0) return;
    selected = Math.max(0, Math.min(count - 1, i));
    const top = selected * rowHeight;
    if (top < offsetY) setOffset(top);
    else if (top + rowHeight > offsetY + viewH) setOffset(top + rowHeight - viewH);
  }

  /** Clic droit sur la ligne `i` : elle devient la sélection, puis le menu s'ouvre. */
  function rowMenu(e: MouseEvent, i: number) {
    const p = row(i);
    if (!onmenu || !p) return;
    e.preventDefault();
    select(i);
    grid.focus({ preventScroll: true });
    onmenu(e.clientX, e.clientY, p);
  }

  function onKeydown(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest("input, button")) return;
    if (onmenu && (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10"))) {
      const p = selectedRow;
      if (!p) return;
      e.preventDefault();
      e.stopPropagation();
      const box = document.getElementById(`${uid}-p${selected}`)?.getBoundingClientRect() ?? grid.getBoundingClientRect();
      onmenu(box.left + 24, box.bottom, p);
      return;
    }
    const page = Math.max(1, Math.floor(viewH / rowHeight) - 1);
    const moves: Record<string, () => void> = {
      ArrowDown: () => select(selected + 1),
      ArrowUp: () => select(selected - 1),
      PageDown: () => select(selected + page),
      PageUp: () => select(selected - page),
      Home: () => select(0),
      End: () => select(count - 1),
      Enter: () => {
        const p = row(selected);
        if (p) onopen?.(p);
      },
    };
    const action = moves[e.key];
    if (action) {
      e.preventDefault();
      action();
    }
  }

  function onFilterKeydown(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || e.key === "Enter") {
      e.preventDefault();
      grid.focus({ preventScroll: true });
    }
  }

  /** Place le curseur dans le filtre par nom (Ctrl+F). */
  export function focusFilter() {
    filterInput?.focus();
    filterInput?.select();
  }

  /** Rend le focus clavier à la liste. */
  export function focus() {
    grid?.focus({ preventScroll: true });
  }

  function sortBy(c: Column) {
    const same = query.sort === c.key;
    query = { ...query, sort: c.key, descending: same ? !query.descending : !!c.descFirst };
  }
  const ariaSort = (c: Column) => (query.sort === c.key ? (query.descending ? "descending" : "ascending") : "none");

  const num = (n: number) => (n > 0 ? String(n) : "");
</script>

<section class="players" style:--row-h="{rowHeight}px" aria-label={t("lists.players.label")}>
  <div class="filterbar">
    <label class="searchbox">
      <span class="visually-hidden">{t("lists.players.filter.label")}</span>
      <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5" /><path d="m10.5 10.5 3 3" /></svg>
      <input
        bind:this={filterInput}
        type="search"
        placeholder={t("lists.players.filter.placeholder")}
        bind:value={query.name}
        onkeydown={onFilterKeydown}
        spellcheck="false"
        autocomplete="off"
      />
    </label>
    <span class="count tabular muted" aria-live="polite">{total === null ? "" : t("lists.players.count", { count: total })}</span>
  </div>

  <div
    bind:this={grid}
    class="grid"
    role="grid"
    aria-label={t("lists.players.gridLabel")}
    aria-rowcount={count + 1}
    aria-colcount={columns.length}
    aria-activedescendant={selectedRow ? `${uid}-p${selected}` : undefined}
    tabindex="0"
    onkeydown={onKeydown}
  >
    <div class="cols head" role="row" aria-rowindex={1}>
      {#each columns as c (c.key)}
        <div role="columnheader" aria-sort={ariaSort(c)} class="cell" class:end={c.end}>
          <button class="sort" class:active={ariaSort(c) !== "none"} title={t(c.title)} onclick={() => sortBy(c)}>
            <span>{t(c.label)}</span>
            <svg viewBox="0 0 10 10" aria-hidden="true" class:desc={query.descending}><path d="M2 6.5 5 3.5l3 3" /></svg>
          </button>
        </div>
      {/each}
    </div>

    <div class="scroller" bind:this={scroller} bind:clientHeight={viewH} onscroll={() => (offsetY = Math.min(maxOffset, scroller.scrollTop))} role="rowgroup">
      <div class="spacer" style:height="{count * rowHeight}px">
        {#each visible as i (i)}
          {@const p = row(i)}
          <!-- Clavier : géré par la grille (aria-activedescendant). -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            id="{uid}-p{i}"
            role="row"
            aria-rowindex={i + 2}
            aria-selected={i === selected}
            tabindex="-1"
            class="cols row"
            class:selected={i === selected}
            class:odd={i % 2 === 1}
            style:transform="translateY({i * rowHeight}px)"
            onclick={() => (select(i), grid.focus({ preventScroll: true }))}
            ondblclick={() => p && onopen?.(p)}
            oncontextmenu={(e) => rowMenu(e, i)}
          >
            {#if p}
              <div role="gridcell" class="cell name">{p.name}</div>
              <div role="gridcell" class="cell end tabular">{fmt(p.games)}</div>
              <div role="gridcell" class="cell end tabular muted">{num(p.maxElo)}</div>
              <div role="gridcell" class="cell end tabular secondary">{num(p.firstYear)}</div>
              <div role="gridcell" class="cell end tabular secondary">{num(p.lastYear)}</div>
            {:else}
              {#each columns as c (c.key)}
                <div role="gridcell" class="cell"><span class="placeholder"></span></div>
              {/each}
            {/if}
          </div>
        {/each}
      </div>

      {#if error}
        <div class="message">
          <p>{t("lists.players.error", { error })}</p>
          <button class="link" onclick={refresh}>{t("lists.retry")}</button>
        </div>
      {:else if total === 0}
        <div class="message">
          {#if applied.name?.trim()}
            <p>{t("lists.players.noMatch", { name: applied.name.trim() })}</p>
            <button class="link" onclick={() => (query = { ...query, name: "" })}>{t("lists.clearFilter")}</button>
          {:else}
            <p>{t("lists.players.empty")}</p>
          {/if}
        </div>
      {/if}
    </div>
  </div>
</section>

<style>
  .players {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
    font-size: var(--text-sm);
  }
  .filterbar {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-1-5) var(--space-2);
    border-bottom: 1px solid var(--border-subtle);
  }
  .filterbar .searchbox {
    flex: 1;
    min-width: 0;
    margin: 0;
  }
  .filterbar .searchbox input {
    width: 100%;
  }
  .count {
    flex: none;
    font-size: var(--text-xs);
  }

  .grid {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .grid:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .grid:focus-visible .row.selected {
    box-shadow: inset 2px 0 0 var(--focus-ring);
  }
  .cols {
    display: grid;
    grid-template-columns: minmax(8rem, 1fr) 4.25rem 4.25rem 3.5rem 3.5rem;
    align-items: center;
  }
  .cell {
    min-width: 0;
    padding: 0 var(--space-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cell.end {
    text-align: right;
  }
  .head {
    flex: none;
    height: 26px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-surface);
  }
  .head .cell {
    padding: 0 var(--space-1);
  }
  .head .end {
    display: flex;
    justify-content: flex-end;
  }
  .sort {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    max-width: 100%;
    height: 22px;
    padding: 0 var(--space-1);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-secondary);
    font-weight: var(--weight-medium);
    cursor: pointer;
  }
  .end .sort {
    flex-direction: row-reverse;
  }
  .sort:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }
  .sort.active {
    color: var(--text-primary);
  }
  .sort svg {
    width: 10px;
    height: 10px;
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
    visibility: hidden;
  }
  .sort.active svg {
    visibility: visible;
  }
  .sort svg.desc {
    transform: rotate(180deg);
  }

  .scroller {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
  }
  .spacer {
    position: relative;
  }
  .row {
    position: absolute;
    inset: 0 0 auto 0;
    height: var(--row-h);
    color: var(--text-primary);
    cursor: default;
  }
  .row.odd {
    background: var(--bg-surface);
  }
  .row:hover {
    background: var(--bg-hover);
  }
  .row.selected {
    background: var(--bg-selected);
  }
  .secondary {
    color: var(--text-secondary);
  }
  .placeholder {
    display: block;
    width: 60%;
    height: 8px;
    border-radius: var(--radius-full);
    background: var(--bg-active);
    opacity: 0.6;
  }
  .message {
    position: absolute;
    inset: var(--space-8) 0 auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-2);
    padding: 0 var(--space-4);
    text-align: center;
    color: var(--text-secondary);
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
</style>
