<script lang="ts" module>
  import type { GameHeader as Header } from "$lib/chess/types";
  /** Partie visée par un clic droit et colonne cliquée (`null` : ailleurs dans la ligne). */
  export type MenuTarget = { header: Header; column: "white" | "black" | "event" | null };
</script>

<script lang="ts">
  // Liste de parties virtualisée : seules les lignes visibles existent dans le DOM,
  // et les en-têtes sont chargés par blocs de 200 au fil du défilement.
  // Au-delà de ~285 000 lignes, la hauteur réelle dépasserait ce que le navigateur
  // sait faire défiler : la barre de défilement est alors mise à l'échelle et la
  // molette / le clavier déplacent la vue ligne par ligne.
  // Sélection de plusieurs lignes : Maj+clic ou Maj+flèches (suite de lignes), Ctrl+clic
  // (une ligne de plus ou de moins), Ctrl+A (toute la liste). Elle est notée par places
  // dans la liste (intervalles), pas par parties : tout sélectionner ne charge rien.
  import { untrack } from "svelte";
  import { getGames } from "$lib/api";
  import type { GameHeader, GameQuery, GameSelection, ResultScore, SortKey } from "$lib/chess/types";
  import { openingTitle } from "$lib/chess/opening";
  import { hasCriteria, withoutFilters } from "$lib/search";
  import { fmt, lower, t, tParts, type PlainKey } from "$lib/i18n/index.svelte";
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
    /**
     * Touche Suppr : supprimer les parties sélectionnées, ou les rétablir si la ligne active
     * est barrée (`deleted` : état voulu).
     */
    ondelete?: (selection: GameSelection, deleted: boolean) => void;
    /** Nombre de lignes sélectionnées (0 si la liste est vide). */
    selectedCount?: number;
    /** Entrée ou double-clic sur une partie. */
    onopen?: (id: number, index: number) => void;
    /** Colonnes réduites (zone Référence) : sans ouverture, nombre de coups ni annotations. */
    compact?: boolean;
    /**
     * Clic droit sur une partie (elle est d'abord sélectionnée si elle ne l'était pas),
     * touche Menu ou Maj+F10 : menu contextuel à ouvrir en (x, y).
     */
    /** Clic droit (ou touche Menu) : partie visée et colonne cliquée (joueur ou tournoi). */
    onmenu?: (x: number, y: number, target?: MenuTarget) => void;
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
    selectedCount = $bindable(0),
    onmenu,
  }: Props = $props();
  const ROW_H = $derived(rowHeight);

  const uid = $props.id();
  const BLOCK = 200;
  const MAX_BLOCKS = 40;
  const MAX_SCROLL_PX = 8_000_000;
  const DEBOUNCE_MS = 180;

  type Column = {
    key: SortKey;
    /** Clé du libellé d'en-tête (traduit à l'affichage). */
    label: PlainKey;
    /** Clé de l'info-bulle ; sans elle : « Trier par <libellé> ». */
    title?: PlainKey;
    align?: "end" | "center";
    filter?: "white" | "black" | "event";
    /** Case à cocher dans la ligne des filtres (parties annotées seulement). */
    check?: boolean;
    /** Premier clic : ordre décroissant (le plus fort, le plus récent, le plus long). */
    descFirst?: boolean;
  };
  const columns: Column[] = [
    { key: "id", label: "lists.games.column.number", title: "lists.games.column.number.title", align: "end" },
    { key: "white", label: "common.white", filter: "white" },
    { key: "whiteElo", label: "lists.games.column.elo", title: "lists.games.column.whiteElo.title", align: "end", descFirst: true },
    { key: "black", label: "common.black", filter: "black" },
    { key: "blackElo", label: "lists.games.column.elo", title: "lists.games.column.blackElo.title", align: "end", descFirst: true },
    { key: "result", label: "lists.games.column.result", align: "center" },
    { key: "event", label: "lists.games.column.event", filter: "event" },
    { key: "date", label: "lists.games.column.date", descFirst: true },
    { key: "eco", label: "lists.games.column.opening", title: "lists.games.column.opening.title" },
    { key: "plycount", label: "lists.games.column.moves", align: "end", descFirst: true },
    {
      key: "annotations",
      label: "lists.games.column.vcs",
      title: "lists.games.column.vcs.title",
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
    anchor = 0;
    ranges = [[0, 1]];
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
    // La sélection reste (Suppr une seconde fois rétablit les mêmes parties) ; elle est
    // bornée à la liste si celle-ci a raccourci.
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
    // Liste vide (base vide, filtre sans résultat) : rien de visible, mais il faut relire
    // le premier bloc pour savoir si des parties sont arrivées (coller, importer).
    if (total === null || total === 0) {
      void applied;
      load(0);
      return;
    }
    const from = Math.floor(Math.max(0, first - BLOCK / 2) / BLOCK);
    const to = Math.floor(Math.min(count - 1, last + BLOCK / 2) / BLOCK);
    for (let b = from; b <= to; b++) load(b);
  });

  // --- Sélection et clavier ---
  /** Ligne active : celle de l'aperçu, que le clavier déplace. */
  let selected = $state(0);
  /** Début d'une sélection étendue avec Maj. */
  let anchor = 0;
  /** Lignes sélectionnées : intervalles [début, fin[ triés et disjoints. */
  let ranges = $state.raw<[number, number][]>([[0, 1]]);
  const selectedRow = $derived(row(selected));
  const isSelected = (i: number) => ranges.some(([a, b]) => i >= a && i < b);
  $effect(() => {
    selectedCount = ranges.reduce((n, [a, b]) => n + Math.max(0, Math.min(b, count) - Math.min(a, count)), 0);
  });

  /** Intervalles triés, ceux qui se touchent fusionnés. */
  function merged(list: [number, number][]): [number, number][] {
    const out: [number, number][] = [];
    for (const [a, b] of [...list].sort((x, y) => x[0] - y[0])) {
      const last = out[out.length - 1];
      if (last && a <= last[1]) last[1] = Math.max(last[1], b);
      else out.push([a, b]);
    }
    return out;
  }

  // Signale la partie sélectionnée dès que sa ligne est chargée.
  $effect(() => {
    const g = selectedRow;
    if (g) untrack(() => onselect?.(g.id, selected, g));
  });

  // Changement de densité : la ligne sélectionnée reste en vue.
  $effect(() => {
    void ROW_H;
    untrack(() => reveal(selected));
  });

  // Liste raccourcie (parties masquées, base changée) : la ligne active reste dans la liste.
  $effect(() => {
    if (total !== null && total > 0 && untrack(() => selected) >= total) untrack(() => select(total! - 1));
  });

  function reveal(i: number) {
    const top = i * ROW_H;
    if (top < offsetY) setOffset(top);
    else if (top + ROW_H > offsetY + viewH) setOffset(top + ROW_H - viewH);
  }

  /**
   * Rend la ligne `i` active. `one` : elle seule est sélectionnée ; `extend` : les lignes
   * depuis le début de la sélection (Maj) ; `toggle` : ajoutée ou retirée (Ctrl+clic).
   */
  function select(i: number, mode: "one" | "extend" | "toggle" = "one") {
    if (count === 0) return;
    const at = Math.max(0, Math.min(count - 1, i));
    if (mode === "extend") {
      ranges = [[Math.min(anchor, at), Math.max(anchor, at) + 1]];
    } else if (mode === "toggle") {
      ranges = isSelected(at)
        ? ranges.flatMap(([a, b]): [number, number][] => (at >= a && at < b ? ([[a, at], [at + 1, b]] as [number, number][]).filter(([x, y]) => y > x) : [[a, b]]))
        : merged([...ranges, [at, at + 1]]);
      anchor = at;
    } else {
      ranges = [[at, at + 1]];
      anchor = at;
    }
    selected = at;
    reveal(at);
  }

  /** Sélectionne toute la liste (Ctrl+A) ; la ligne active ne change pas. */
  export function selectAll() {
    if (count === 0) return;
    ranges = [[0, count]];
    anchor = 0;
  }

  /** Parties sélectionnées, à transmettre au backend (copier, exporter, supprimer) ; `null` si aucune. */
  export function getSelection(): GameSelection | null {
    if (count === 0 || selectedCount === 0) return null;
    return { query: { ...applied }, ranges: ranges.map(([a, b]): [number, number] => [a, Math.min(b, count)]) };
  }

  /** Toute la liste affichée (résultat d'une recherche) ; `null` si elle est vide. */
  export function getAll(): GameSelection | null {
    return count === 0 ? null : { query: { ...applied }, ranges: null };
  }

  /** Suppr : supprime la sélection, ou la rétablit si la ligne active est barrée. */
  export function deleteSelection() {
    const sel = getSelection();
    const g = row(selected);
    if (sel && g && ondelete) ondelete(sel, !g.deleted);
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

  /** Clic droit sur la ligne `i` : la sélection est gardée si la ligne en fait partie. */
  function rowMenu(e: MouseEvent, i: number) {
    if (!onmenu) return;
    e.preventDefault();
    if (!isSelected(i)) select(i);
    grid.focus({ preventScroll: true });
    const g = row(i);
    const col = (e.target as Element | null)?.closest<HTMLElement>("[data-col]")?.dataset.col as MenuTarget["column"] | undefined;
    onmenu(e.clientX, e.clientY, g ? { header: g, column: col ?? null } : undefined);
  }

  function onKeydown(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest("input, button")) return;
    if (onmenu && (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10"))) {
      e.preventDefault();
      e.stopPropagation();
      const r = document.getElementById(`${uid}-r${selected}`)?.getBoundingClientRect() ?? grid.getBoundingClientRect();
      const g = row(selected);
      onmenu(r.left + 24, r.bottom, g ? { header: g, column: null } : undefined);
      return;
    }
    const page = Math.max(1, Math.floor(viewH / ROW_H) - 1);
    // Maj : la sélection s'étend jusqu'à la nouvelle ligne active.
    const mode = e.shiftKey ? "extend" : "one";
    const ctrl = e.ctrlKey || e.metaKey;
    if (ctrl && !e.altKey && (e.key === "a" || e.key === "A")) {
      e.preventDefault();
      selectAll();
      return;
    }
    if (ctrl || e.altKey) return;
    const moves: Record<string, () => void> = {
      ArrowDown: () => select(selected + 1, mode),
      ArrowUp: () => select(selected - 1, mode),
      PageDown: () => select(selected + page, mode),
      PageUp: () => select(selected - page, mode),
      Home: () => select(0, mode),
      End: () => select(count - 1, mode),
      Enter: () => open(selected),
      Delete: deleteSelection,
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

  const VCS: { bit: number; letter: string; name: PlainKey }[] = [
    { bit: 2, letter: "V", name: "lists.games.vcs.variants" },
    { bit: 4, letter: "C", name: "lists.games.vcs.comments" },
    { bit: 1, letter: "S", name: "lists.games.vcs.symbols" },
  ];
  const vcsTitle = (a: number) =>
    a ? t("lists.games.annotated", { kinds: VCS.filter((x) => a & x.bit).map((x) => t(x.name)).join(", ") }) : "";
</script>

<!-- Grille ARIA : le focus reste sur la grille, la ligne active est désignée par
     aria-activedescendant (les lignes hors de la vue n'existent pas dans le DOM). -->
<div
  bind:this={grid}
  class="list"
  class:compact
  style:--row-h="{ROW_H}px"
  role="grid"
  aria-label={t("lists.games.label")}
  aria-rowcount={count + 2}
  aria-multiselectable="true"
  aria-colcount={compact ? COMPACT_COLUMNS : columns.length}
  aria-activedescendant={selectedRow ? `${uid}-r${selected}` : undefined}
  tabindex="0"
  onkeydown={onKeydown}
>
  <div class="head" role="rowgroup">
    <div class="cols" role="row" aria-rowindex={1}>
      {#each columns as c (c.key)}
        <div role="columnheader" aria-sort={ariaSort(c)} class="cell {c.align ?? ''}">
          <button class="sort" class:active={ariaSort(c) !== "none"} title={c.title ? t(c.title) : t("lists.games.sortBy", { label: lower(t(c.label)) })} onclick={() => sortBy(c)}>
            <span>{t(c.label)}</span>
            <svg viewBox="0 0 10 10" aria-hidden="true" class:desc={query.descending}><path d="M2 6.5 5 3.5l3 3" /></svg>
          </button>
        </div>
      {/each}
    </div>
    <div class="cols filters" role="row" aria-rowindex={2}>
      {#each columns as c (c.key)}
        <div role="gridcell" class="cell">
          {#if c.check}
            <label class="check" title={t("lists.games.filter.annotated.title")}>
              <input
                type="checkbox"
                checked={!!query.annotated}
                onchange={(e) => (query = { ...query, annotated: e.currentTarget.checked })}
                aria-label={t("lists.games.filter.annotated.label")}
              />
            </label>
          {:else if c.filter}
            {@const f = c.filter}
            <input
              class="filter"
              type="search"
              placeholder={t("lists.games.filter.placeholder")}
              aria-label={t("lists.games.filterBy", { label: lower(t(c.label)) })}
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
            aria-selected={isSelected(i)}
            tabindex="-1"
            class="cols row"
            class:selected={isSelected(i)}
            class:active={i === selected}
            class:odd={i % 2 === 1}
            class:deleted={!!g?.deleted}
            class:rapid={g?.cadence === "rapid"}
            class:blitz={g?.cadence === "blitz"}
            title={g?.deleted
              ? t("lists.games.deleted")
              : g?.cadence === "rapid"
                ? t("lists.games.cadence.rapid")
                : g?.cadence === "blitz"
                  ? t("lists.games.cadence.blitz")
                  : undefined}
            style:transform="translateY({i * ROW_H - offsetY}px)"
            onclick={(e) => (select(i, e.shiftKey ? "extend" : e.ctrlKey || e.metaKey ? "toggle" : "one"), grid.focus({ preventScroll: true }))}
            ondblclick={() => open(i)}
            oncontextmenu={(e) => rowMenu(e, i)}
          >
            {#if g}
              <div role="gridcell" class="cell end tabular muted num">{fmt(g.id + 1)}</div>
              <div role="gridcell" class="cell name" data-col="white">{name(g.white)}</div>
              <div role="gridcell" class="cell end tabular muted">{elo(g.whiteElo)}</div>
              <div role="gridcell" class="cell name" data-col="black">{name(g.black)}</div>
              <div role="gridcell" class="cell end tabular muted">{elo(g.blackElo)}</div>
              <div role="gridcell" class="cell center tabular">{result(g.result)}</div>
              <div role="gridcell" class="cell name secondary" data-col="event">{name(g.event)}</div>
              <div role="gridcell" class="cell tabular secondary">{date(g.date)}</div>
              <div role="gridcell" class="cell secondary" title={openingTitle(g)}>
                <OpeningLabel h={g} />
              </div>
              <div role="gridcell" class="cell end tabular secondary">
                {#if g.hasError}
                  <span class="warn" title={t("lists.games.truncated")}>!</span>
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
        <p>{t("lists.games.error", { error })}</p>
        <button class="link" onclick={retry}>{t("lists.retry")}</button>
      </div>
    {:else if total === 0}
      <div class="message">
        {#if hasColumnFilters}
          <p>{t("lists.games.empty.filters")}</p>
          <button class="link" onclick={clearFilters}>{t("lists.clearFilters")}</button>
        {:else}
          <p>{t("lists.games.empty.base")}</p>
          <p class="muted">
            {#each tParts("lists.games.empty.hint") as part, i (i)}{#if typeof part === "string"}{part}{:else}<kbd>Ctrl</kbd>+<kbd>I</kbd>{/if}{/each}
          </p>
        {/if}
      </div>
    {/if}
  </div>

  <!-- Légende des couleurs de cadence (déjà annoncée par le title de chaque ligne). -->
  <div class="legend" aria-hidden="true">
    <span class="key rapid"></span>{t("lists.games.cadence.rapid")}
    <span class="key blitz"></span>{t("lists.games.cadence.blitz")}
  </div>
</div>

<style>
  .list {
    --cols: 4.75rem minmax(9rem, 1.3fr) 3.5rem minmax(9rem, 1.3fr) 3.5rem 4.5rem minmax(9rem, 1.4fr) 6.25rem
      minmax(10rem, 1.6fr) 4rem 3.75rem;
    display: flex;
    flex-direction: column;
    min-width: 1056px;
    height: 100%;
    font-size: var(--text-sm);
  }

  .list.compact {
    --cols: minmax(7rem, 1.3fr) 3.25rem minmax(7rem, 1.3fr) 3.25rem 3.75rem minmax(7rem, 1.2fr) 5.75rem;
    min-width: 560px;
  }
  .list.compact .cols > :nth-child(1),
  .list.compact .cols > :nth-child(n + 9) {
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
  .list:focus-visible .row.active {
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
    /* Maj+clic sélectionne des lignes, pas du texte. */
    user-select: none;
  }
  .row.odd {
    background: var(--bg-surface);
  }
  /* Cadence rapide / blitz : ligne entière teintée + liseré à gauche (le liseré reste
     visible au survol et en sélection, la couleur de fond cède la place). */
  .row.rapid {
    --cadence: var(--cadence-rapid);
    background: var(--cadence-rapid-bg);
  }
  .row.blitz {
    --cadence: var(--cadence-blitz);
    background: var(--cadence-blitz-bg);
  }
  .row.rapid::before,
  .row.blitz::before {
    content: "";
    position: absolute;
    inset: 0 auto 0 0;
    width: 3px;
    background: var(--cadence);
  }
  .row:hover {
    background: var(--bg-hover);
  }
  .row.rapid:hover,
  .row.blitz:hover {
    background: color-mix(in srgb, var(--cadence) 28%, var(--bg-hover));
  }
  .row.selected,
  .row.selected:hover {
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

  .legend {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--space-1);
    height: 20px;
    padding: 0 var(--space-2);
    border-top: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .key {
    width: 14px;
    height: 10px;
    border-left: 3px solid;
    border-radius: 1px;
  }
  .key + .key {
    margin-left: var(--space-2);
  }
  .key.rapid {
    border-color: var(--cadence-rapid);
    background: var(--cadence-rapid-bg);
  }
  .key.blitz {
    border-color: var(--cadence-blitz);
    background: var(--cadence-blitz-bg);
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
