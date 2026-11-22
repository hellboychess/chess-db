<script lang="ts">
  // Liste des tournois d'une base : nom, lieu, nombre de parties, Elo moyen et dates.
  // Triable par colonne, filtrable par nom ou lieu. Même principe que la liste des joueurs :
  // virtualisée, seules les lignes visibles existent, chargées par blocs de 200.
  import { untrack } from "svelte";
  import { getTournaments } from "$lib/api";
  import type { TournamentQuery, TournamentRow, TournamentSortKey } from "$lib/chess/types";
  import { fmt, t, type PlainKey } from "$lib/i18n/index.svelte";

  type Props = {
    base: string;
    /** Hauteur d'une ligne, en px (densité choisie dans les Paramètres). */
    rowHeight?: number;
    /** Tournoi sélectionné (clic, flèches). */
    onselect?: (row: TournamentRow) => void;
    /** Entrée ou double-clic sur un tournoi. */
    onopen?: (row: TournamentRow) => void;
    /**
     * Clic droit sur un tournoi (il est d'abord sélectionné), touche Menu ou Maj+F10 :
     * menu contextuel à ouvrir en (x, y), pour le tournoi `row`.
     */
    onmenu?: (x: number, y: number, row: TournamentRow) => void;
  };
  let { base, rowHeight = 22, onselect, onopen, onmenu }: Props = $props();

  const uid = $props.id();
  const BLOCK = 200;
  const MAX_BLOCKS = 40;
  const DEBOUNCE_MS = 180;

  /** `label` et `title` sont des clés de catalogue, traduites à l'affichage. */
  type Column = { key?: TournamentSortKey; label: PlainKey; title?: PlainKey; end?: boolean; descFirst?: boolean };
  const columns: Column[] = [
    { key: "name", label: "lists.tournaments.column.name", title: "lists.tournaments.column.name.title" },
    { key: "year", label: "lists.tournaments.column.year", title: "lists.tournaments.column.year.title", descFirst: true },
    { key: "site", label: "lists.tournaments.column.site", title: "lists.tournaments.column.site.title" },
    { key: "games", label: "lists.tournaments.column.games", title: "lists.tournaments.column.games.title", end: true, descFirst: true },
    {
      key: "averageElo",
      label: "lists.tournaments.column.averageElo",
      title: "lists.tournaments.column.averageElo.title",
      end: true,
      descFirst: true,
    },
    { label: "lists.tournaments.column.dates" },
  ];

  let query = $state<TournamentQuery>({ name: "", sort: "year", descending: true });
  let applied = $state<TournamentQuery>(untrack(() => ({ ...query })));
  let total = $state<number | null>(null);
  let generation = 0;
  $effect(() => {
    const next = { ...query };
    const textChanged = next.name !== untrack(() => applied.name);
    const t = setTimeout(() => reset(next), textChanged ? DEBOUNCE_MS : 0);
    return () => clearTimeout(t);
  });

  let blocks = $state.raw(new Map<number, TournamentRow[]>());
  const inflight = new Map<number, Promise<void>>();
  let error = $state("");

  function reset(next: TournamentQuery) {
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
      const page = await getTournaments(base, applied, b * BLOCK, BLOCK);
      if (gen !== generation) return;
      total = page.total;
      const next = new Map(blocks).set(b, page.tournaments);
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

  const row = (i: number): TournamentRow | undefined => blocks.get(Math.floor(i / BLOCK))?.[i % BLOCK];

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
    const r = selectedRow;
    if (r) untrack(() => onselect?.(r));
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
    const r = row(i);
    if (!onmenu || !r) return;
    e.preventDefault();
    select(i);
    grid.focus({ preventScroll: true });
    onmenu(e.clientX, e.clientY, r);
  }

  function onKeydown(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest("input, button")) return;
    if (onmenu && (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10"))) {
      const r = selectedRow;
      if (!r) return;
      e.preventDefault();
      e.stopPropagation();
      const box = document.getElementById(`${uid}-t${selected}`)?.getBoundingClientRect() ?? grid.getBoundingClientRect();
      onmenu(box.left + 24, box.bottom, r);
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
        const r = row(selected);
        if (r) onopen?.(r);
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

  /** Place le curseur dans le filtre (Ctrl+F). */
  export function focusFilter() {
    filterInput?.focus();
    filterInput?.select();
  }

  /** Rend le focus clavier à la liste. */
  export function focus() {
    grid?.focus({ preventScroll: true });
  }

  function sortBy(c: Column) {
    if (!c.key) return;
    const same = query.sort === c.key;
    query = { ...query, sort: c.key, descending: same ? !query.descending : !!c.descFirst };
  }
  const ariaSort = (c: Column) => (c.key && query.sort === c.key ? (query.descending ? "descending" : "ascending") : undefined);

  const elo = (n: number) => (n > 0 ? String(Math.round(n)) : "");
  /** `AAAA.MM.JJ` vers `JJ.MM.AAAA` ; les parties inconnues (`??`) sont omises. */
  function dateText(s: string): string {
    return s
      .split(".")
      .reverse()
      .filter((part) => part && !part.includes("?"))
      .join(".");
  }
  /**
   * Plage de dates : une seule date si le début et la fin sont égaux, rien si elles sont
   * inconnues ; l'année n'est écrite qu'une fois si elle est commune (« 03.01 – 12.01.2025 »).
   */
  function dates(r: TournamentRow): string {
    const a = dateText(r.firstDate);
    const b = dateText(r.lastDate);
    if (!a || !b || a === b) return a || b;
    const [pa, pb] = [a.split("."), b.split(".")];
    if (pa.length === 3 && pb.length === 3 && pa[2] === pb[2]) return `${pa[0]}.${pa[1]} – ${b}`;
    return `${a} – ${b}`;
  }
</script>

<section class="tournaments" style:--row-h="{rowHeight}px" aria-label={t("lists.tournaments.label")}>
  <div class="filterbar">
    <label class="searchbox">
      <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5" /><path d="m10.5 10.5 3 3" /></svg>
      <input
        bind:this={filterInput}
        type="search"
        placeholder={t("lists.tournaments.filter.placeholder")}
        aria-label={t("lists.tournaments.filter.label")}
        bind:value={query.name}
        onkeydown={onFilterKeydown}
        spellcheck="false"
        autocomplete="off"
      />
    </label>
    <span class="count tabular muted" aria-live="polite">{total === null ? "" : t("lists.tournaments.count", { count: total })}</span>
  </div>

  <div
    bind:this={grid}
    class="grid"
    role="grid"
    aria-label={t("lists.tournaments.label")}
    aria-rowcount={count + 1}
    aria-colcount={columns.length}
    aria-activedescendant={selectedRow ? `${uid}-t${selected}` : undefined}
    tabindex="0"
    onkeydown={onKeydown}
  >
    <div class="cols head" role="row" aria-rowindex={1}>
      {#each columns as c, ci (ci)}
        <div role="columnheader" aria-sort={ariaSort(c)} class="cell" class:end={c.end}>
          {#if c.key}
            <button class="sort" class:active={ariaSort(c) !== undefined} title={c.title ? t(c.title) : undefined} onclick={() => sortBy(c)}>
              <span>{t(c.label)}</span>
              <svg viewBox="0 0 10 10" aria-hidden="true" class:desc={query.descending}><path d="M2 6.5 5 3.5l3 3" /></svg>
            </button>
          {:else}
            <span class="static">{t(c.label)}</span>
          {/if}
        </div>
      {/each}
    </div>

    <div class="scroller" bind:this={scroller} bind:clientHeight={viewH} onscroll={() => (offsetY = Math.min(maxOffset, scroller.scrollTop))} role="rowgroup">
      <div class="spacer" style:height="{count * rowHeight}px">
        {#each visible as i (i)}
          {@const r = row(i)}
          <!-- Clavier : géré par la grille (aria-activedescendant). -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            id="{uid}-t{i}"
            role="row"
            aria-rowindex={i + 2}
            aria-selected={i === selected}
            tabindex="-1"
            class="cols row"
            class:selected={i === selected}
            class:odd={i % 2 === 1}
            style:transform="translateY({i * rowHeight}px)"
            onclick={() => (select(i), grid.focus({ preventScroll: true }))}
            ondblclick={() => r && onopen?.(r)}
            oncontextmenu={(e) => rowMenu(e, i)}
          >
            {#if r}
              <div role="gridcell" class="cell name" title={r.name}>{r.name}</div>
              <div role="gridcell" class="cell tabular secondary">{r.year}</div>
              <div role="gridcell" class="cell secondary" title={r.site}>{r.site}</div>
              <div role="gridcell" class="cell end tabular">{fmt(r.games)}</div>
              <div role="gridcell" class="cell end tabular muted" title={r.averageElo > 0 ? t("lists.tournaments.averageEloTitle") : undefined}>{elo(r.averageElo)}</div>
              <div role="gridcell" class="cell tabular secondary">{dates(r)}</div>
            {:else}
              {#each columns as _, ci (ci)}
                <div role="gridcell" class="cell"><span class="placeholder"></span></div>
              {/each}
            {/if}
          </div>
        {/each}
      </div>

      {#if error}
        <div class="message">
          <p>{t("lists.tournaments.error", { error })}</p>
          <button class="link" onclick={refresh}>{t("lists.retry")}</button>
        </div>
      {:else if total === 0}
        <div class="message">
          {#if applied.name?.trim()}
            <p>{t("lists.tournaments.noMatch")}</p>
            <button class="link" onclick={() => (query = { ...query, name: "" })}>{t("lists.clearFilter")}</button>
          {:else}
            <p>{t("lists.tournaments.empty")}</p>
          {/if}
        </div>
      {/if}
    </div>
  </div>
</section>

<style>
  .tournaments {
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
    grid-template-columns: minmax(10rem, 1.5fr) 4rem minmax(6rem, 0.7fr) 4.25rem 4.5rem 9.5rem;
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
  .static {
    display: inline-flex;
    align-items: center;
    height: 22px;
    padding: 0 var(--space-1);
    color: var(--text-secondary);
    font-weight: var(--weight-medium);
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
