<script lang="ts">
  // Zone Référence de la fenêtre Partie : dans la base de référence, les parties qui
  // atteignent la position affichée (transpositions comprises), leur score et les
  // joueurs les plus notables qui l'ont eue. Les parties sont présentées comme dans
  // l'explorateur de lichess : une partie sur deux lignes (Elo et nom des Blancs,
  // puis des Noirs), le résultat dans une pastille, l'année et le mois. Deux
  // classements : les meilleures (Elo moyen) ou les plus récentes. La liste se
  // charge par pages en descendant, jusqu'à MAX_GAMES parties ; toutes les parties
  // de la position : Partie › Rechercher cette position dans la base.
  // Double-clic ou Entrée sur une partie : elle s'ouvre dans une nouvelle fenêtre ;
  // ↑ ↓ passent d'une partie à l'autre. Clic droit (ou touche Menu) : ouvrir, copier,
  // copier vers une base, exporter en PGN — la partie, ou toutes celles de la position.
  import { untrack } from "svelte";
  import { copyGames, exportGames, getGames, pickSaveFile } from "$lib/api";
  import ScoreBar from "./ScoreBar.svelte";
  import ContextMenu from "$lib/components/ui/ContextMenu.svelte";
  import CopyToBaseDialog from "$lib/components/games/CopyToBaseDialog.svelte";
  import type { MenuItem } from "$lib/components/shell/MenuBar.svelte";
  import { fmt, t, tParts } from "$lib/i18n/index.svelte";
  import type { GameHeader, GameSelection, PositionTree, SortKey } from "$lib/chess/types";

  type Props = {
    /** Base de référence (dossier) ; `null` si aucune. */
    base: string | null;
    baseName: string;
    fen: string;
    tree: PositionTree | null;
    /** Message à la place du contenu (pas de base, index absent, erreur). */
    message?: string;
    onopen: (id: number) => void;
    /** Copie la partie `id` dans la partie courante : en commentaire, ou en variante à partir de la position. */
    onattach?: (id: number, as: "comment" | "variation") => void;
    /** Message bref pour la barre d'état (copie faite, export…). */
    onmessage?: (text: string) => void;
    /** Erreur à montrer dans une fenêtre (copie ou export impossible). */
    onerror?: (title: string, e: unknown) => void;
  };
  let { base, baseName, fen, tree, message = "", onopen, onattach, onmessage, onerror }: Props = $props();

  const pct =(points: number, n: number) => (n ? `${Math.round((points * 100) / n)} %` : "–");

  const PAGE = 100;
  const MAX_GAMES = 1000;
  /** La liste suit la position après une courte pause : parcourir une partie au clavier ne relance pas une requête par coup. */
  const PAUSE_MS = 150;

  let order = $state<"best" | "recent">("best");
  const sortKey = (o: typeof order): SortKey => (o === "best" ? "averageElo" : "date");

  // --- Parties chargées ---
  let shownFen = $state(untrack(() => fen));
  let games = $state.raw<GameHeader[]>([]);
  let total = $state<number | null>(null);
  let loading = $state(false);
  let error = $state("");
  let selected = $state<number | null>(null);
  let generation = 0;

  $effect(() => {
    const f = fen;
    if (f === untrack(() => shownFen)) return;
    const t = setTimeout(() => (shownFen = f), PAUSE_MS);
    return () => clearTimeout(t);
  });

  // Nouvelle position, autre base ou autre classement : la liste repart du début.
  $effect(() => {
    const [b, f, o] = [base, shownFen, order];
    if (!b) return;
    generation++;
    games = [];
    total = null;
    selected = null;
    error = "";
    untrack(() => list && (list.scrollTop = 0));
    void untrack(() => more(b, f, o));
  });

  async function more(b = base, f = shownFen, o = order) {
    if (!b || loading) return;
    if (total !== null && games.length >= Math.min(total, MAX_GAMES)) return;
    const gen = generation;
    loading = true;
    try {
      const page = await getGames(b, { position: f, sort: sortKey(o), descending: true }, games.length, PAGE);
      if (gen !== generation) return;
      games = [...games, ...page.games];
      total = page.total;
    } catch (e) {
      if (gen === generation) error = String(e);
    } finally {
      loading = false;
      // Une autre position a été demandée pendant le chargement : on la charge.
      if (gen !== generation) void more();
    }
  }

  function onscroll(e: Event) {
    const el = e.currentTarget as HTMLElement;
    if (el.scrollTop + el.clientHeight > el.scrollHeight - 200) void more();
  }

  // --- Présentation ---
  const known = (s: string) => (s && s !== "?" ? s : "");
  /** « 2025.10.07 » → « 2025-10 » ; « 2025.??.?? » → « 2025 ». */
  function month(date: string): string {
    const [y, m] = date.split(".");
    if (!y || y.includes("?")) return "";
    return m && !m.includes("?") ? `${y}-${m}` : y;
  }
  function resultOf(r: string): { text: string; kind: "white" | "black" | "draw" | "none" } {
    if (r === "1-0") return { text: "1-0", kind: "white" };
    if (r === "0-1") return { text: "0-1", kind: "black" };
    if (r === "1/2-1/2") return { text: "½-½", kind: "draw" };
    return { text: "*", kind: "none" };
  }
  function details(g: GameHeader): string {
    const event = known(g.event);
    const round = known(g.round);
    return [event && round ? `${event} (${round})` : event, known(g.site), g.date.replace(/\.\?\?/g, "")].filter(Boolean).join(" · ");
  }

  // --- Menu contextuel : la partie, ou toutes celles de la position ---
  let menu = $state<{ x: number; y: number; index: number } | null>(null);
  let copyToOpen = $state(false);
  let copyToSel = $state.raw<GameSelection | null>(null);
  let copyToWhat = $state("");
  let working = $state(false);

  /** La partie `index` de la liste, ou (`null`) toutes les parties de la position. */
  function selectionOf(index: number | null): GameSelection {
    return {
      query: { position: shownFen, sort: sortKey(order), descending: true },
      ranges: index === null ? null : [[index, index + 1]],
    };
  }
  function openMenu(e: MouseEvent, i: number) {
    e.preventDefault();
    selected = i;
    menu = { x: e.clientX, y: e.clientY, index: i };
  }
  function copyTo(index: number | null) {
    copyToSel = selectionOf(index);
    copyToWhat = index === null ? t("engine.ref.copyWhatPosition", { count: total ?? 0 }) : t("engine.ref.copyWhatGame");
    copyToOpen = true;
  }
  async function copy(index: number) {
    if (!base) return;
    try {
      await copyGames(base, selectionOf(index));
      onmessage?.(t("engine.ref.copiedClipboard"));
    } catch (e) {
      onerror?.(t("engine.ref.copyFailed"), e);
    }
  }
  async function exportPgn(index: number | null) {
    if (!base || working) return;
    const g = index === null ? null : games[index];
    const name = g
      ? `${known(g.white) || "?"} - ${known(g.black) || "?"}`
      : t("engine.ref.defaultName", { base: baseName || t("engine.ref.defaultBase") });
    const path = await pickSaveFile(
      index === null ? t("engine.ref.exportPositionTitle") : t("engine.ref.exportGameTitle"),
      `${name.replace(/[\\/:*?"<>|]+/g, " ").trim() || t("engine.ref.defaultBase")}.pgn`,
    );
    if (!path) return;
    working = true;
    try {
      const r = await exportGames(base, selectionOf(index), path, () => {});
      onmessage?.(t("engine.ref.exported", { count: r.games, file: path.split(/[\\/]/).pop()! }));
    } catch (e) {
      onerror?.(t("engine.ref.exportFailed"), e);
    } finally {
      working = false;
    }
  }
  const menuEntries = $derived.by((): MenuItem[] => {
    if (!menu) return [];
    const i = menu.index;
    const g = games[i];
    const all = total ?? 0;
    return [
      { label: t("engine.ref.openGame"), shortcut: t("engine.shortcut.enter"), run: () => g && onopen(g.id), disabled: !g },
      { label: t("engine.ref.attachComment"), run: () => g && onattach?.(g.id, "comment"), disabled: !g || !onattach },
      { label: t("engine.ref.attachVariation"), run: () => g && onattach?.(g.id, "variation"), disabled: !g || !onattach },
      "separator",
      { label: t("engine.ref.copyGame"), run: () => void copy(i), disabled: !g },
      { label: t("engine.ref.copyGameTo"), run: () => copyTo(i), disabled: !g },
      { label: t("engine.ref.exportGame"), run: () => void exportPgn(i), disabled: !g || working },
      "separator",
      { label: t("engine.ref.copyPosition", { count: all }), run: () => copyTo(null), disabled: !all },
      { label: t("engine.ref.exportPosition", { count: all }), run: () => void exportPgn(null), disabled: !all || working },
    ];
  });

  // --- Clavier ---
  let list = $state<HTMLDivElement>();
  function focusRow(i: number) {
    const rows = list?.querySelectorAll<HTMLElement>(".game");
    const k = Math.max(0, Math.min(i, (rows?.length ?? 1) - 1));
    rows?.[k]?.focus();
    selected = k;
    if (k >= games.length - 5) void more();
  }
  function rowKey(e: KeyboardEvent, i: number, g: GameHeader) {
    const moves: Record<string, number> = { ArrowDown: i + 1, ArrowUp: i - 1, PageDown: i + 10, PageUp: i - 10, Home: 0, End: games.length - 1 };
    if (e.key === "Enter") {
      e.preventDefault();
      onopen(g.id);
    } else if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) {
      e.preventDefault();
      e.stopPropagation();
      const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
      menu = { x: r.left + 24, y: r.bottom, index: i };
    } else if (e.key in moves) {
      e.preventDefault();
      e.stopPropagation();
      focusRow(moves[e.key]);
    }
  }
</script>

<div class="reference">
  {#if message}
    <p class="message">{message}</p>
  {:else if tree && base}
    <div class="summary">
      <span class="tabular" title={t("engine.ref.baseTitle", { base: baseName })}>
        {#each tParts("engine.gamesCount", { count: tree.games }) as part, k (k)}{#if typeof part === "string"}{part}{:else}<strong>{fmt(tree.games)}</strong>{/if}{/each}{#if baseName}<span class="muted"> · {baseName}</span>{/if}
      </span>
      {#if tree.games}
        <span class="bar"><ScoreBar score={tree.score} /></span>
      {/if}
    </div>
    {#if tree.players.length}
      <div class="players" aria-label={t("engine.ref.playersAria")}>
        <span class="label muted">{t("engine.ref.players")}</span>
        {#each tree.players as p (p.id)}
          <span
            class="player"
            title={t("engine.ref.player", { name: p.name, elo: p.elo || t("engine.eloUnknown"), count: p.games, score: pct(p.points, p.scored) })}
          >
            {p.name}{#if p.elo}&nbsp;<span class="muted tabular">{p.elo}</span>{/if}&nbsp;<span class="muted tabular">({p.games})</span>
          </span>
        {/each}
      </div>
    {/if}
    <div class="tabs" role="radiogroup" aria-label={t("engine.ref.tabsAria")}>
      <button role="radio" aria-checked={order === "best"} class:on={order === "best"} onclick={() => (order = "best")} title={t("engine.ref.bestHint")}>{t("engine.ref.best")}</button>
      <button role="radio" aria-checked={order === "recent"} class:on={order === "recent"} onclick={() => (order = "recent")} title={t("engine.ref.recentHint")}>{t("engine.ref.recent")}</button>
    </div>
    <div class="games" bind:this={list} {onscroll} role="listbox" aria-label={t("engine.ref.listAria")}>
      {#each games as g, i (g.id)}
        {@const r = resultOf(g.result)}
        <div
          class="game"
          class:odd={i % 2 === 1}
          class:selected={selected === i}
          role="option"
          tabindex={selected === i || (selected === null && i === 0) ? 0 : -1}
          aria-selected={selected === i}
          title={details(g) ? t("engine.ref.rowTitle", { details: details(g) }) : t("engine.ref.rowHint")}
          onclick={() => (selected = i)}
          ondblclick={() => onopen(g.id)}
          oncontextmenu={(e) => openMenu(e, i)}
          onkeydown={(e) => rowKey(e, i, g)}
        >
          <span class="elo tabular">{g.whiteElo || ""}</span>
          <span class="name">{known(g.white) || "?"}</span>
          <span class="elo tabular">{g.blackElo || ""}</span>
          <span class="name">{known(g.black) || "?"}</span>
          <span class="result {r.kind} tabular">{r.text}</span>
          <span class="date tabular">{month(g.date)}</span>
        </div>
      {/each}
      {#if error}
        <p class="message">{t("engine.ref.unavailable", { error })}</p>
      {:else if loading && !games.length}
        <p class="message">{t("engine.ref.searching")}</p>
      {:else if total !== null && total > MAX_GAMES && games.length >= MAX_GAMES}
        <p class="foot muted">{t("engine.ref.truncated", { max: fmt(MAX_GAMES), total: fmt(total) })}</p>
      {/if}
    </div>
  {:else}
    <p class="message">{t("engine.ref.searching")}</p>
  {/if}
</div>

{#if menu}
  <ContextMenu x={menu.x} y={menu.y} entries={menuEntries} label={t("engine.ref.menuLabel")} onclose={() => (menu = null)} />
{/if}
{#if base}
  <CopyToBaseDialog
    bind:open={copyToOpen}
    source={base}
    selection={copyToSel}
    what={copyToWhat}
    ondone={(r, name) => onmessage?.(t("engine.ref.copiedTo", { count: r.games, name }))}
  />
{/if}

<style>
  .reference {
    display: flex;
    flex-direction: column;
    height: 100%;
    font-size: var(--text-sm);
  }
  .message {
    margin: var(--space-3);
    color: var(--text-muted);
  }
  .summary {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-1-5) var(--space-2);
    border-bottom: 1px solid var(--border-subtle);
    white-space: nowrap;
  }
  .summary > span:first-child {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .summary .bar {
    flex: 1;
    min-width: 6rem;
    max-width: 16rem;
  }
  .players {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    gap: var(--space-0-5) var(--space-3);
    max-height: calc(2 * 18px + 2 * var(--space-1));
    overflow: hidden;
    line-height: 18px;
    padding: var(--space-1) var(--space-2);
    border-bottom: 1px solid var(--border-subtle);
    font-size: var(--text-xs);
  }
  .player {
    white-space: nowrap;
  }
  .label {
    font-weight: var(--weight-medium);
  }
  .muted {
    color: var(--text-muted);
  }

  /* Meilleures / récentes : deux onglets discrets. */
  .tabs {
    display: flex;
    flex: none;
    gap: var(--space-1);
    padding: var(--space-1) var(--space-2) 0;
    border-bottom: 1px solid var(--border);
  }
  .tabs button {
    margin-bottom: -1px;
    padding: var(--space-1) var(--space-2);
    border: 0;
    border-bottom: 2px solid transparent;
    background: none;
    color: var(--text-secondary);
    font: inherit;
    font-size: var(--text-xs);
    cursor: pointer;
  }
  .tabs button:hover {
    color: var(--text-primary);
  }
  .tabs button.on {
    border-bottom-color: var(--accent);
    color: var(--text-primary);
    font-weight: var(--weight-medium);
  }
  .tabs button:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }

  /* Une partie sur deux lignes : Elo et nom des Blancs, puis des Noirs ;
     résultat et date à droite, sur la hauteur des deux lignes. */
  .games {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .game {
    display: grid;
    grid-template-columns: 2.6rem minmax(0, 1fr) auto auto;
    grid-template-rows: 18px 18px;
    align-items: center;
    column-gap: var(--space-2);
    padding: 4px var(--space-2);
    border-bottom: 1px solid var(--border-subtle);
    cursor: default;
    user-select: none;
  }
  .game.odd {
    background: color-mix(in srgb, var(--bg-hover) 45%, transparent);
  }
  .game:hover {
    background: var(--bg-hover);
  }
  .game.selected {
    background: var(--bg-selected);
  }
  .game:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .elo {
    grid-column: 1;
    color: var(--text-muted);
    text-align: right;
  }
  .name {
    grid-column: 2;
    overflow: hidden;
    color: var(--text-primary);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .result {
    grid-column: 3;
    grid-row: 1 / 3;
    min-width: 3.2rem;
    padding: 1px var(--space-1-5);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
    text-align: center;
  }
  /* Pastille du résultat : claire si les Blancs gagnent, sombre si ce sont les Noirs, grise pour la nulle. */
  .result.white {
    background: #e8e7e3;
    color: #222;
  }
  .result.black {
    background: #2b2a28;
    color: #eee;
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }
  .result.draw {
    background: #6f6e6b;
    color: #f2f2f2;
  }
  .result.none {
    color: var(--text-muted);
  }
  .date {
    grid-column: 4;
    grid-row: 1 / 3;
    min-width: 3.4rem;
    color: var(--text-secondary);
    text-align: right;
    white-space: nowrap;
  }
  .foot {
    margin: var(--space-2);
    font-size: var(--text-xs);
  }
</style>
