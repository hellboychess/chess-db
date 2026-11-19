<script lang="ts">
  // Fiche du joueur sélectionné dans l'onglet Joueurs : en tête son bilan, puis
  // ses tournois (parties, score) et ses parties, dans deux zones séparées par
  // une barre déplaçable. Choisir un tournoi restreint la liste à ses parties.
  import { untrack } from "svelte";
  import GameList, { type MenuTarget } from "$lib/components/games/GameList.svelte";
  import Splitter from "$lib/components/ui/Splitter.svelte";
  import { getPlayer } from "$lib/api";
  import type { GameQuery, PlayerDetail, PlayerEvent, PlayerRow, Score } from "$lib/chess/types";

  type Props = {
    base: string;
    player: PlayerRow | null;
    /** Hauteur de la zone des tournois, en px (disposition mémorisée). */
    eventsHeight: number;
    defaultEventsHeight: number;
    rowHeight?: number;
    /** Partie sélectionnée dans la liste du joueur. */
    onselect?: (id: number, index: number) => void;
    onopen?: (id: number) => void;
    /** Clic droit sur une partie du joueur (voir GameList). */
    onmenu?: (x: number, y: number, target?: MenuTarget) => void;
  };
  let { base, player, eventsHeight = $bindable(), defaultEventsHeight, rowHeight = 22, onselect, onopen, onmenu }: Props = $props();

  let detail = $state.raw<PlayerDetail | null>(null);
  let error = $state("");
  let eventId = $state<number | null>(null);
  let query = $state<GameQuery>({ player: "", white: "", black: "", event: "", sort: "date", descending: true, playerId: null, eventId: null });
  let list = $state<GameList>();

  // Nouveau joueur : fiche rechargée, liste de ses parties (le tri choisi est gardé).
  let request = 0;
  $effect(() => {
    const p = player;
    const n = ++request;
    untrack(() => {
      eventId = null;
      query = { ...query, white: "", black: "", event: "", player: "", playerId: p?.id ?? null, eventId: null };
    });
    if (!p) {
      detail = null;
      return;
    }
    getPlayer(base, p.id)
      .then((d) => {
        if (n === request) (detail = d), (error = "");
      })
      .catch((e) => {
        if (n === request) error = String(e);
      });
  });

  function chooseEvent(id: number | null) {
    eventId = id;
    query = { ...query, eventId: id };
  }

  /** Recharge la fiche et la liste (après un import). */
  export function refresh() {
    const p = player;
    if (p) getPlayer(base, p.id).then((d) => (detail = d)).catch(() => {});
    list?.refresh();
  }

  /** Parties sélectionnées dans la liste du joueur (copier, exporter) ; `null` si aucune. */
  export function getSelection() {
    return list?.getSelection() ?? null;
  }

  /** Donne le focus clavier à la liste des parties du joueur. */
  export function focusGames() {
    list?.focus();
  }

  // --- Mise en forme ---
  const fmt = (n: number) => n.toLocaleString("fr-FR");
  const scored = (s: Score) => s.wins + s.draws + s.losses;
  function points(s: Score): string {
    const half = s.draws % 2 === 1;
    const whole = s.wins + Math.floor(s.draws / 2);
    return half ? (whole === 0 ? "½" : `${fmt(whole)}½`) : fmt(whole);
  }
  const percent = (s: Score) => (scored(s) ? `${Math.round(((s.wins + s.draws / 2) / scored(s)) * 100)} %` : "");
  const scoreText = (s: Score) => (scored(s) ? `${points(s)} / ${fmt(scored(s))}` : "—");
  const record = (s: Score) => `+${s.wins} =${s.draws} −${s.losses}`;
  const add = (a: Score, b: Score): Score => ({ wins: a.wins + b.wins, draws: a.draws + b.draws, losses: a.losses + b.losses, unknown: a.unknown + b.unknown });
  const year = (d: string) => (/^\d{4}/.test(d) ? d.slice(0, 4) : "");
  function period(e: PlayerEvent): string {
    const [a, b] = [year(e.firstDate), year(e.lastDate)];
    return a && b && a !== b ? `${a}–${b}` : a || b;
  }
  const fullDate = (d: string) => d.replace(/\.\?\?/g, "").split(".").reverse().join("/");
  function dates(e: PlayerEvent): string {
    if (!year(e.lastDate)) return "Date inconnue";
    return e.firstDate === e.lastDate ? fullDate(e.lastDate) : `Du ${fullDate(e.firstDate)} au ${fullDate(e.lastDate)}`;
  }
  const eventName = (e: PlayerEvent) => (e.id === 0 || e.name === "?" ? "Tournoi inconnu" : e.name);
  const years = (p: PlayerRow) =>
    p.firstYear && p.lastYear ? (p.firstYear === p.lastYear ? `${p.firstYear}` : `${p.firstYear}–${p.lastYear}`) : "";

  // --- Tri des tournois (clic sur un en-tête ; « Tous les tournois » reste en tête) ---
  type EventSort = "name" | "date" | "games" | "points" | "percent";
  type EventColumn = { key: EventSort; label: string; title: string; end?: boolean; descFirst?: boolean };
  const eventColumns: EventColumn[] = [
    { key: "name", label: "Tournoi", title: "Trier par nom de tournoi" },
    { key: "date", label: "Période", title: "Trier par date", end: true, descFirst: true },
    { key: "games", label: "Parties", title: "Trier par nombre de parties", end: true, descFirst: true },
    { key: "points", label: "Score", title: "Trier par points marqués", end: true, descFirst: true },
    { key: "percent", label: "%", title: "Trier par pourcentage", end: true, descFirst: true },
  ];
  let eventSort = $state<{ key: EventSort; descending: boolean }>({ key: "date", descending: true });
  function sortEventsBy(c: EventColumn) {
    const same = eventSort.key === c.key;
    eventSort = { key: c.key, descending: same ? !eventSort.descending : !!c.descFirst };
  }
  const ariaSort = (c: EventColumn) => (eventSort.key === c.key ? (eventSort.descending ? "descending" : "ascending") : "none");
  const pts = (s: Score) => s.wins + s.draws / 2;
  const pct = (s: Score) => (scored(s) ? pts(s) / scored(s) : -1);
  const dateKey = (d: string) => (year(d) ? d : "");
  const collator = new Intl.Collator("fr", { sensitivity: "base", numeric: true });
  function compareEvents(a: PlayerEvent, b: PlayerEvent): number {
    const k = eventSort.key;
    const c =
      k === "name"
        ? collator.compare(eventName(a), eventName(b))
        : k === "date"
          ? dateKey(a.lastDate).localeCompare(dateKey(b.lastDate))
          : k === "games"
            ? a.games - b.games
            : k === "points"
              ? pts(a.score) - pts(b.score)
              : pct(a.score) - pct(b.score);
    // À égalité : le plus récent d'abord, puis par nom.
    return (eventSort.descending ? -c : c) || dateKey(b.lastDate).localeCompare(dateKey(a.lastDate)) || collator.compare(eventName(a), eventName(b));
  }

  const total = $derived(detail ? add(detail.white, detail.black) : null);
  const current = $derived(detail && detail.player.id === player?.id ? detail : null);
  const events = $derived(current ? [...current.events].sort(compareEvents) : []);

  let bodyH = $state(0);
  const eventsMax = $derived(Math.max(100, bodyH - 160));
  const eventsH = $derived(Math.max(80, Math.min(eventsHeight, eventsMax)));
</script>

<section class="panel" aria-label="Fiche du joueur">
  {#if !player}
    <p class="empty muted">Choisissez un joueur dans la liste.</p>
  {:else}
    <header class="card">
      <h2 class="name">{player.name}</h2>
      <p class="facts tabular">
        <span>{fmt(player.games)} partie{player.games > 1 ? "s" : ""}</span>
        {#if player.maxElo}<span>Elo max {player.maxElo}</span>{/if}
        {#if years(player)}<span>{years(player)}</span>{/if}
      </p>
      {#if current && total}
        <p class="facts tabular">
          <span title="Points marqués sur les parties terminées">Score <strong>{scoreText(total)}</strong> {percent(total)}</span>
          <span title="Gains, nulles et pertes avec les Blancs"><span class="swatch white" aria-hidden="true"></span>Blancs {record(current.white)}</span>
          <span title="Gains, nulles et pertes avec les Noirs"><span class="swatch black" aria-hidden="true"></span>Noirs {record(current.black)}</span>
        </p>
      {:else if error}
        <p class="error">Impossible de lire la fiche : {error}</p>
      {/if}
    </header>

    <div class="body" bind:clientHeight={bodyH}>
      <div class="events" style:height="{eventsH}px" role="region" aria-label="Tournois du joueur">
        <div class="ecols ehead" role="toolbar" aria-label="Trier les tournois">
          {#each eventColumns as c (c.key)}
            <span class="hcell" class:end={c.end} aria-sort={ariaSort(c)}>
              <button class="sort" class:active={ariaSort(c) !== "none"} title={c.title} onclick={() => sortEventsBy(c)}>
                <span>{c.label}</span>
                <svg viewBox="0 0 10 10" aria-hidden="true" class:desc={eventSort.descending}><path d="M2 6.5 5 3.5l3 3" /></svg>
              </button>
            </span>
          {/each}
        </div>
        <ul class="elist" aria-label="Tournois">
          {#if current && total}
            <li>
              <button class="ecols erow all" class:selected={eventId === null} aria-pressed={eventId === null} onclick={() => chooseEvent(null)}>
                <span class="ename">Tous les tournois ({fmt(current.events.length)})</span>
                <span class="end tabular secondary">{years(current.player)}</span>
                <span class="end tabular">{fmt(current.player.games)}</span>
                <span class="end tabular">{scoreText(total)}</span>
                <span class="end tabular secondary">{percent(total)}</span>
              </button>
            </li>
            {#each events as e (e.id)}
              <li>
                <button class="ecols erow" class:selected={eventId === e.id} aria-pressed={eventId === e.id} title="{eventName(e)} — {dates(e)}" onclick={() => chooseEvent(eventId === e.id ? null : e.id)}>
                  <span class="ename" class:muted={e.id === 0}>{eventName(e)}</span>
                  <span class="end tabular secondary">{period(e)}</span>
                  <span class="end tabular">{e.games}</span>
                  <span class="end tabular">{scoreText(e.score)}</span>
                  <span class="end tabular secondary">{percent(e.score)}</span>
                </button>
              </li>
            {/each}
          {/if}
        </ul>
      </div>
      <Splitter
        orientation="horizontal"
        bind:size={eventsHeight}
        min={80}
        max={eventsMax}
        defaultSize={defaultEventsHeight}
        label="Hauteur de la liste des tournois"
      />
      <div class="games">
        <GameList bind:this={list} {base} bind:query {rowHeight} {onselect} onopen={(id) => onopen?.(id)} {onmenu} />
      </div>
    </div>
  {/if}
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
    font-size: var(--text-sm);
  }
  .empty {
    padding: var(--space-8) var(--space-4);
    text-align: center;
  }
  .card {
    flex: none;
    display: flex;
    flex-direction: column;
    gap: var(--space-0-5);
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--border);
    background: var(--bg-surface);
  }
  .name {
    margin: 0;
    font-size: var(--text-lg);
    font-weight: var(--weight-semibold);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-4);
    color: var(--text-secondary);
  }
  .facts strong {
    color: var(--text-primary);
    font-weight: var(--weight-semibold);
  }
  .swatch {
    display: inline-block;
    width: 9px;
    height: 9px;
    margin-right: var(--space-1);
    border-radius: var(--radius-full);
    border: 1px solid var(--stat-border);
    vertical-align: -1px;
  }
  .swatch.white {
    background: var(--stat-white);
  }
  .swatch.black {
    background: var(--stat-black);
  }
  .error {
    color: var(--danger);
  }

  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .events {
    flex: none;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .ecols {
    display: grid;
    grid-template-columns: minmax(8rem, 1fr) 5.5rem 3.75rem 6.5rem 3.25rem;
    align-items: center;
    gap: 0 var(--space-2);
    padding: 0 var(--space-3);
  }
  .end {
    text-align: right;
  }
  .ehead {
    flex: none;
    height: 26px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-weight: var(--weight-medium);
  }
  .ehead {
    padding: 0 var(--space-3) 0 var(--space-2);
  }
  .hcell {
    display: flex;
    min-width: 0;
  }
  .hcell.end {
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
    font: inherit;
    font-weight: var(--weight-medium);
    cursor: pointer;
  }
  .hcell.end .sort {
    flex-direction: row-reverse;
    margin-right: calc(-1 * var(--space-1));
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
  .elist {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }
  .erow {
    width: 100%;
    height: var(--row-h, 22px);
    border: 0;
    background: none;
    color: var(--text-primary);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  li:nth-child(even) .erow {
    background: var(--bg-surface);
  }
  .erow:hover {
    background: var(--bg-hover) !important;
  }
  .erow.selected {
    background: var(--bg-selected) !important;
  }
  .erow:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .erow.all .ename {
    font-weight: var(--weight-medium);
  }
  .ename {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .secondary {
    color: var(--text-secondary);
  }
  .games {
    flex: 1;
    min-height: 0;
    overflow-x: auto;
  }
</style>
