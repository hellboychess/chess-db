<script lang="ts">
  // Liste de parties virtualisée : seules les lignes visibles existent dans le DOM,
  // et les en-têtes sont chargés par blocs de 200 au fil du défilement.
  // Au-delà de ~285 000 lignes, la hauteur réelle dépasserait ce que le navigateur
  // sait faire défiler : la barre de défilement est alors mise à l'échelle et la
  // molette / le clavier déplacent la vue ligne par ligne.
  import { untrack } from "svelte";
  import { getGames } from "$lib/api";
  import type { GameHeader, GameQuery, ResultScore, SortKey } from "$lib/chess/types";
  import { openingTitle } from "$lib/chess/opening";
  import { hasCriteria, withoutFilters } from "$lib/search";
  import OpeningLabel from "./OpeningLabel.svelte";

  type Props = {
    /** Dossier de la base dont la liste montre les parties. */
    base: string;
    /** Filtres et tri ; les champs texte sont appliqués après une courte pause de frappe. */
    query: GameQuery;
    /** Nombre de parties correspondant à la requête (null pendant le premier chargement). */
    total?: number | null;
    /** Score des parties de la liste quand elle est filtrée par position (sinon null). */
    score?: ResultScore | null;
    /** Hauteur d'une ligne, en px (densité choisie dans les Paramètres). */
    rowHeight?: number;
    /** Partie sélectionnée (clic, flèches) : son numéro, sa place dans la liste et son en-tête. */
    onselect?: (id: number, index: number, header: GameHeader) => void;
    /** Touche Suppr : supprimer la partie sélectionnée, ou la rétablir (`deleted` : état voulu). */
    ondelete?: (id: number, deleted: boolean) => void;
    /** Entrée ou double-clic sur une partie. */
    onopen?: (id: number, index: number) => void;
    /** Colonnes réduites (zone Référence) : sans ouverture, nombre de coups ni annotations. */
    compact?: boolean;
  };

  let {
    base,
    query = $bindable(),
    total = $bindable(null),
    score = $bindable(null),
    rowHeight = 22,
    onselect,
    ondelete,
    onopen,
    compact = false,
  }: Props = $props();
  const ROW_H = $derived(rowHeight);

  const uid = $props.id();
  const BLOCK = 200;
  const MAX_BLOCKS = 40;
  const MAX_SCROLL_PX = 8_000_000;
  const DEBOUNCE_MS = 180;

  type Column = {
    key: SortKey;
    label: string;
    title?: string;
    align?: "end" | "center";
    filter?: "white" | "black" | "event";
    /** Case à cocher dans la ligne des filtres (parties annotées seulement). */
    check?: boolean;
    /** Premier clic : ordre décroissant (le plus fort, le plus récent, le plus long). */
    descFirst?: boolean;
  };
  const columns: Column[] = [
    { key: "white", label: "Blancs", filter: "white" },
    { key: "whiteElo", label: "Elo", title: "Elo des Blancs", align: "end", descFirst: true },
    { key: "black", label: "Noirs", filter: "black" },
    { key: "blackElo", label: "Elo", title: "Elo des Noirs", align: "end", descFirst: true },
    { key: "result", label: "Résultat", align: "center" },
    { key: "event", label: "Tournoi", filter: "event" },
    { key: "date", label: "Date", descFirst: true },
    { key: "eco", label: "Ouverture", title: "Trier par code ECO" },
    { key: "plycount", label: "Coups", align: "end", descFirst: true },
    {
      key: "annotations",
      label: "VCS",
      title: "Annotations : V variantes, C commentaires, S symboles (trier : parties commentées d'abord)",
      align: "center",
      descFirst: true,
      check: true,
    },
  ];

  // --- Requête appliquée (texte : après une pause de frappe ; tri : immédiat) ---
  let applied = $state<GameQuery>(untrack(() => ({ ...query })));
  let generation = 0;
  $effect(() => {
    const next = { ...query };
    const textChanged = (["player", "white", "black", "event", "site"] as const).some(
      (k) => (next[k] ?? "") !== (untrack(() => applied[k]) ?? ""),
    );
    const t = setTimeout(() => reset(next), textChanged ? DEBOUNCE_MS : 0);
    return () => clearTimeout(t);
  });

  // --- Blocs chargés ---
  let blocks = $state.raw(new Map<number, GameHeader[]>());
  const inflight = new Map<number, Promise<void>>();
  let error = $state("");

  function reset(next: GameQuery) {
    if (JSON.stringify(next) === JSON.stringify(applied)) return;
    generation++;
    applied = next;
    blocks = new Map();
    inflight.clear();
    error = "";
    total = null;
    score = null;
    selected = 0;
    setOffset(0);
  }

  /** Charge le bloc `b` ; la promesse se résout quand il est disponible (ou en échec). */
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
      const page = await getGames(base, applied, b * BLOCK, BLOCK);
      if (gen !== generation) return;
      total = page.total;
      score = page.score ?? null;
      const next = new Map(blocks).set(b, page.games);
      // On garde les blocs proches de la vue, on oublie les plus lointains.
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
  function retry() {
    generation++;
    blocks = new Map();
    inflight.clear();
    error = "";
    attempt++;
  }

  const row = (i: number): GameHeader | undefined => blocks.get(Math.floor(i / BLOCK))?.[i % BLOCK];

  // --- Géométrie et défilement ---
  let grid: HTMLDivElement;
  let scroller: HTMLDivElement;
  let viewH = $state(0);
  let offsetY = $state(0); // position dans la liste complète, en px de contenu
  let expectedScrollTop = -1;

  const count = $derived(total ?? 0);
  const contentH = $derived(count * ROW_H);
  const scrollH = $derived(Math.min(contentH, MAX_SCROLL_PX));
  const maxOffset = $derived(Math.max(0, contentH - viewH));
  const ratio = $derived(scrollH > viewH ? maxOffset / (scrollH - viewH) : 1);
  const first = $derived(Math.floor(offsetY / ROW_H));
  const last = $derived(Math.min(count, Math.ceil((offsetY + viewH) / ROW_H)));
  const visible = $derived(Array.from({ length: Math.max(0, last - first) }, (_, k) => first + k));

  function setOffset(o: number) {
    offsetY = Math.max(0, Math.min(maxOffset, o));
    if (scroller) {
      expectedScrollTop = Math.round(offsetY / ratio);
      scroller.scrollTop = expectedScrollTop;
    }
  }

  function onScroll() {
    // Défilement provoqué par setOffset : offsetY fait déjà foi (plus précis que scrollTop).
    if (Math.abs(scroller.scrollTop - expectedScrollTop) <= 1) return;
    expectedScrollTop = -1;
    offsetY = Math.min(maxOffset, scroller.scrollTop * ratio);
  }

  // Écouteur non passif : il doit pouvoir empêcher le défilement natif.
  $effect(() => {
    scroller.addEventListener("wheel", onWheel, { passive: false });
    return () => scroller.removeEventListener("wheel", onWheel);
  });
  function onWheel(e: WheelEvent) {
    if (ratio <= 1 || e.ctrlKey) return; // défilement natif tant que tout tient
    e.preventDefault();
    const unit = e.deltaMode === 1 ? ROW_H : e.deltaMode === 2 ? viewH : 1;
    setOffset(offsetY + e.deltaY * unit);
  }

  // Charge les blocs visibles et un peu de marge de chaque côté.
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

  // Signale la partie sélectionnée dès que sa ligne est chargée.
  $effect(() => {
    const g = selectedRow;
    if (g) untrack(() => onselect?.(g.id, selected, g));
  });

  // Changement de densité : la ligne sélectionnée reste en vue.
  $effect(() => {
    void ROW_H;
    untrack(() => select(selected));
  });

  function select(i: number) {
    if (count === 0) return;
    selected = Math.max(0, Math.min(count - 1, i));
    const top = selected * ROW_H;
    if (top < offsetY) setOffset(top);
    else if (top + ROW_H > offsetY + viewH) setOffset(top + ROW_H - viewH);
  }

  function open(i: number) {
    const g = row(i);
    if (g) onopen?.(g.id, i);
  }

  /** Recharge la liste (après un import : la base a changé). */
  export function refresh() {
    retry();
  }

  /** Rend le focus clavier à la liste (retour depuis la vue d'une partie). */
  export function focus() {
    grid?.focus({ preventScroll: true });
  }

  /**
   * Sélectionne la ligne `index` (bornée à la liste) et la rend visible, puis
   * renvoie le numéro de sa partie, en chargeant son bloc au besoin.
   * Sert à passer à la partie précédente ou suivante depuis la vue d'une partie.
   */
  export async function selectAt(index: number): Promise<{ id: number; index: number } | null> {
    if (count === 0) return null;
    select(index);
    const i = selected;
    await load(Math.floor(i / BLOCK));
    const g = row(i);
    return g ? { id: g.id, index: i } : null;
  }

  function onKeydown(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest("input, button")) return;
    const page = Math.max(1, Math.floor(viewH / ROW_H) - 1);
    const moves: Record<string, () => void> = {
      ArrowDown: () => select(selected + 1),
      ArrowUp: () => select(selected - 1),
      PageDown: () => select(selected + page),
      PageUp: () => select(selected - page),
      Home: () => select(0),
      End: () => select(count - 1),
      Enter: () => open(selected),
      Delete: () => {
        const g = row(selected);
        if (g && ondelete) ondelete(g.id, !g.deleted);
      },
    };
    const action = moves[e.key];
    if (action) {
      e.preventDefault();
      action();
    }
  }

  // --- En-têtes ---
  function sortBy(c: Column) {
    const same = (query.sort ?? "id") === c.key;
    query = { ...query, sort: c.key, descending: same ? !query.descending : !!c.descFirst };
  }
  const ariaSort = (c: Column) =>
    (query.sort ?? "id") === c.key ? (query.descending ? "descending" : "ascending") : "none";

  // Filtres effaçables d'ici (pas le joueur ou le tournoi imposés par la fiche d'un joueur).
  const hasColumnFilters = $derived(hasCriteria(query) || !!query.player?.trim());
  function clearFilters() {
    query = withoutFilters(query);
  }

  // --- Mise en forme ---
  const elo = (n: number) => (n > 0 ? n : "");
  const result = (r: string) => (r === "1/2-1/2" ? "½-½" : r);
  const date = (d: string) => d.replace(/\.\?\?/g, "").replace(/^\?{4}.*/, "");
  const name = (s: string) => (s === "?" ? "" : s);
  const moves = (plies: number) => Math.ceil(plies / 2);
  /** Colonnes gardées en présentation réduite (les premières). */
  const COMPACT_COLUMNS = 7;

  const VCS = [
    { bit: 2, letter: "V", name: "variantes" },
    { bit: 4, letter: "C", name: "commentaires" },
    { bit: 1, letter: "S", name: "symboles" },
  ];
  const vcsTitle = (a: number) =>
    a ? `Annotée : ${VCS.filter((x) => a & x.bit).map((x) => x.name).join(", ")}` : "";
</script>

<!-- Grille ARIA : le focus reste sur la grille, la ligne active est désignée par
     aria-activedescendant (les lignes hors de la vue n'existent pas dans le DOM). -->
<div
  bind:this={grid}
  class="list"
  class:compact
  style:--row-h="{ROW_H}px"
  role="grid"
  aria-label="Parties"
  aria-rowcount={count + 2}
  aria-colcount={compact ? COMPACT_COLUMNS : columns.length}
  aria-activedescendant={selectedRow ? `${uid}-r${selected}` : undefined}
  tabindex="0"
  onkeydown={onKeydown}
>
  <div class="head" role="rowgroup">
    <div class="cols" role="row" aria-rowindex={1}>
      {#each columns as c (c.key)}
        <div role="columnheader" aria-sort={ariaSort(c)} class="cell {c.align ?? ''}">
          <button class="sort" class:active={ariaSort(c) !== "none"} title={c.title ?? `Trier par ${c.label.toLowerCase()}`} onclick={() => sortBy(c)}>
            <span>{c.label}</span>
            <svg viewBox="0 0 10 10" aria-hidden="true" class:desc={query.descending}><path d="M2 6.5 5 3.5l3 3" /></svg>
          </button>
        </div>
      {/each}
    </div>
    <div class="cols filters" role="row" aria-rowindex={2}>
      {#each columns as c (c.key)}
        <div role="gridcell" class="cell">
          {#if c.check}
            <label class="check" title="N'afficher que les parties annotées (variantes, commentaires ou symboles)">
              <input
                type="checkbox"
                checked={!!query.annotated}
                onchange={(e) => (query = { ...query, annotated: e.currentTarget.checked })}
                aria-label="Parties annotées seulement"
              />
            </label>
          {:else if c.filter}
            {@const f = c.filter}
            <input
              class="filter"
              type="search"
              placeholder="Filtrer"
              aria-label="Filtrer par {c.label.toLowerCase()}"
              value={query[f] ?? ""}
              oninput={(e) => (query = { ...query, [f]: e.currentTarget.value })}
              spellcheck="false"
              autocomplete="off"
            />
          {/if}
        </div>
      {/each}
    </div>
  </div>

  <div class="scroller" bind:this={scroller} bind:clientHeight={viewH} onscroll={onScroll} role="rowgroup">
    <div class="spacer" style:height="{scrollH}px">
      <div class="window" style:transform="translateY({Math.round(offsetY / ratio)}px)" style:height="{viewH}px">
        {#each visible as i (i)}
          {@const g = row(i)}
          <!-- Clavier : géré par la grille (aria-activedescendant). -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            id="{uid}-r{i}"
            role="row"
            aria-rowindex={i + 3}
            aria-selected={i === selected}
            tabindex="-1"
            class="cols row"
            class:selected={i === selected}
            class:odd={i % 2 === 1}
            class:deleted={!!g?.deleted}
            title={g?.deleted ? "Partie supprimée : elle disparaîtra au compactage de la base (Suppr pour la rétablir)" : undefined}
            style:transform="translateY({i * ROW_H - offsetY}px)"
            onclick={() => (select(i), grid.focus({ preventScroll: true }))}
            ondblclick={() => open(i)}
          >
            {#if g}
              <div role="gridcell" class="cell name">{name(g.white)}</div>
              <div role="gridcell" class="cell end tabular muted">{elo(g.whiteElo)}</div>
              <div role="gridcell" class="cell name">{name(g.black)}</div>
              <div role="gridcell" class="cell end tabular muted">{elo(g.blackElo)}</div>
              <div role="gridcell" class="cell center tabular">{result(g.result)}</div>
              <div role="gridcell" class="cell name secondary">{name(g.event)}</div>
              <div role="gridcell" class="cell tabular secondary">{date(g.date)}</div>
              <div role="gridcell" class="cell secondary" title={openingTitle(g)}>
                <OpeningLabel h={g} />
              </div>
              <div role="gridcell" class="cell end tabular secondary">
                {#if g.hasError}
                  <span class="warn" title="Partie tronquée à l'import : un coup illégal a arrêté la lecture">!</span>
                {/if}
                {moves(g.plycount)}
              </div>
              <div role="gridcell" class="cell center vcs" title={vcsTitle(g.annotations)}>
                {#each VCS as x (x.bit)}<span class:on={(g.annotations & x.bit) !== 0}>{x.letter}</span>{/each}
              </div>
            {:else}
              {#each columns as c (c.key)}
                <div role="gridcell" class="cell"><span class="placeholder"></span></div>
              {/each}
            {/if}
          </div>
        {/each}
      </div>
    </div>

    {#if error}
      <div class="message">
        <p>Impossible de charger les parties : {error}</p>
        <button class="link" onclick={retry}>Réessayer</button>
      </div>
    {:else if total === 0}
      <div class="message">
        {#if hasColumnFilters}
          <p>Aucune partie ne correspond à ces filtres.</p>
          <button class="link" onclick={clearFilters}>Effacer les filtres</button>
        {:else}
          <p>La base est vide.</p>
          <p class="muted">Ajoutez des parties avec Fichier › Importer un PGN dans cette base (<kbd>Ctrl</kbd>+<kbd>I</kbd>).</p>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .list {
    --cols: minmax(9rem, 1.3fr) 3.5rem minmax(9rem, 1.3fr) 3.5rem 4.5rem minmax(9rem, 1.4fr) 6.25rem minmax(10rem, 1.6fr)
      4rem 3.75rem;
    display: flex;
    flex-direction: column;
    min-width: 980px;
    height: 100%;
    font-size: var(--text-sm);
  }

  .list.compact {
    --cols: minmax(7rem, 1.3fr) 3.25rem minmax(7rem, 1.3fr) 3.25rem 3.75rem minmax(7rem, 1.2fr) 5.75rem;
    min-width: 560px;
  }
  .list.compact .cols > :nth-child(n + 8) {
    display: none;
  }
  .cols {
    display: grid;
    grid-template-columns: var(--cols);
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
  .cell.center {
    text-align: center;
  }

  /* --- En-têtes --- */
  .head {
    flex: none;
    border-bottom: 1px solid var(--border);
    background: var(--bg-surface);
  }
  .head .cols {
    height: 26px;
  }
  .head .cell {
    padding: 0 var(--space-1);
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
  .head .end {
    display: flex;
    justify-content: flex-end;
  }
  .head .center {
    display: flex;
    justify-content: center;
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

  .filters {
    padding-bottom: var(--space-1);
  }
  .filters .cell {
    padding: 0 var(--space-1);
  }
  .filter {
    width: 100%;
    height: 22px;
    padding: 0 var(--space-1-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    color: var(--text-primary);
    font-size: var(--text-xs);
  }
  .filter::placeholder {
    color: var(--text-muted);
  }
  .filter:hover {
    border-color: var(--border-strong);
  }

  /* --- Corps --- */
  .list:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .list:focus-visible .row.selected {
    box-shadow: inset 2px 0 0 var(--focus-ring);
  }
  .scroller {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    outline-offset: -2px;
  }
  .spacer {
    position: relative;
    overflow: hidden;
  }
  .window {
    position: absolute;
    inset: 0 0 auto 0;
    overflow: hidden;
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
  /* Partie supprimée : barrée et estompée, comme dans ChessBase. */
  .row.deleted .cell {
    color: var(--text-muted);
    text-decoration: line-through;
  }
  .secondary {
    color: var(--text-secondary);
  }
  /* Colonne VCS : lettres à place fixe, seules les présentes sont visibles. */
  .vcs {
    display: flex;
    justify-content: center;
    gap: 2px;
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
    letter-spacing: 0.02em;
  }
  .vcs span {
    visibility: hidden;
    color: var(--accent);
  }
  .vcs span.on {
    visibility: visible;
  }
  .filters .check {
    display: flex;
    justify-content: center;
    align-items: center;
    height: 22px;
    cursor: pointer;
  }
  .filters .check input {
    margin: 0;
    accent-color: var(--accent-solid);
    cursor: pointer;
  }
  .warn {
    margin-right: var(--space-1);
    color: var(--warning);
    font-weight: var(--weight-bold);
    cursor: help;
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
    inset: var(--space-10) 0 auto;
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
