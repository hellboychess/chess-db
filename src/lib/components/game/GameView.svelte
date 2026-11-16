<script lang="ts">
  // Vue d'une partie : échiquier, navigation dans les coups, notation et en-tête.
  // Raccourcis (hors champs de saisie) : ← → coup par coup, ↑ ↓ / Origine Fin
  // début et fin, F retourner l'échiquier ; avec une liste de parties :
  // Page↑ Page↓ partie précédente / suivante, Échap retour à la liste.
  import { tick, type Snippet } from "svelte";
  import Board from "$lib/components/board/Board.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import { pieceSets, type PieceSetId } from "$lib/chess/pieces";
  import { saveSettings, settings } from "$lib/settings.svelte";
  import { figurine, givesCheck } from "$lib/chess/notation";
  import type { Color } from "$lib/chess/board";
  import type { Game } from "$lib/chess/types";

  type Props = {
    game: Game;
    /** Retour à la liste des parties (bouton et Échap). */
    onback?: () => void;
    /** Place de la partie dans la liste (0 = première), pour « Partie 3 sur 120 ». */
    position?: { index: number; total: number } | null;
    onprevgame?: () => void;
    onnextgame?: () => void;
    /** Une autre partie est en cours de chargement. */
    loading?: boolean;
    footer?: Snippet;
  };

  let { game, onback, position = null, onprevgame, onnextgame, loading = false, footer }: Props = $props();

  let ply = $state(0);
  let orientation = $state<Color>("white");

  // Nouvelle partie : retour à la position de départ (l'orientation est conservée).
  $effect.pre(() => {
    void game;
    ply = 0;
  });

  const last = $derived(game.moves.length);
  const current = $derived(ply > 0 ? game.moves[ply - 1] : null);
  const fen = $derived(current ? current.fen : game.startFen);

  // Numéro du premier coup et camp qui le joue (une partie peut partir d'une FEN).
  const startFields = $derived(game.startFen.split(" "));
  const blackStarts = $derived(startFields[1] === "b");
  const firstMoveNumber = $derived(Number(startFields[5]) || 1);

  type Row = { number: number; white: number | null; black: number | null };
  const rows = $derived.by(() => {
    const out: Row[] = [];
    let i = 0;
    let number = firstMoveNumber;
    if (blackStarts && last > 0) {
      out.push({ number, white: null, black: 1 });
      i = 1;
      number++;
    }
    for (; i < last; i += 2, number++) {
      out.push({ number, white: i + 1, black: i + 1 < last ? i + 2 : null });
    }
    return out;
  });

  const go = (p: number) => (ply = Math.max(0, Math.min(last, p)));
  const flip = () => (orientation = orientation === "white" ? "black" : "white");

  const hasPrev = $derived(!!onprevgame && !!position && position.index > 0);
  const hasNext = $derived(!!onnextgame && !!position && position.index < position.total - 1);

  function onKeydown(e: KeyboardEvent) {
    const t = e.target;
    if (t instanceof Element && t.closest("input, textarea, select, [contenteditable]")) return;
    if (e.ctrlKey || e.metaKey || e.altKey || e.defaultPrevented) return;
    const actions: Record<string, (() => void) | undefined> = {
      ArrowLeft: () => go(ply - 1),
      ArrowRight: () => go(ply + 1),
      ArrowUp: () => go(0),
      ArrowDown: () => go(last),
      Home: () => go(0),
      End: () => go(last),
      f: flip,
      F: flip,
      PageUp: hasPrev ? onprevgame : undefined,
      PageDown: hasNext ? onnextgame : undefined,
      Escape: onback,
    };
    const action = actions[e.key];
    if (action) {
      e.preventDefault();
      action();
    }
  }

  // Le coup courant reste visible dans la liste.
  let moveList: HTMLElement;
  $effect(() => {
    void ply;
    tick().then(() => moveList?.querySelector(".current")?.scrollIntoView({ block: "nearest" }));
  });


  const h = $derived(game.header);
  const elo = (n: number) => (n > 0 ? String(n) : "");
  const resultText = (r: string) => r.replace("1/2", "½").replace("1/2", "½");
  const fmt = (n: number) => n.toLocaleString("fr-FR");
</script>

<svelte:window onkeydown={onKeydown} />

<div class="viewer">
  <div class="board-col">
    <div class="board-wrap">
      <Board
        {fen}
        pieceSet={settings.pieceSet}
        {orientation}
        lastMove={current?.uci ?? null}
        check={current ? givesCheck(current.san) : false}
        label="Échiquier, {ply === 0 ? 'position de départ' : `après ${current?.san}`}"
      />
    </div>

    <div class="controls" role="toolbar" aria-label="Navigation dans la partie">
      <Button variant="ghost" onclick={() => go(0)} disabled={ply === 0} aria-label="Début" title="Début (Origine)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 3v10M12.5 3.5 6.5 8l6 4.5z" /></svg>
      </Button>
      <Button variant="ghost" onclick={() => go(ply - 1)} disabled={ply === 0} aria-label="Coup précédent" title="Coup précédent (←)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10.5 3.5 4.5 8l6 4.5z" /></svg>
      </Button>
      <Button variant="ghost" onclick={() => go(ply + 1)} disabled={ply === last} aria-label="Coup suivant" title="Coup suivant (→)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 3.5 11.5 8l-6 4.5z" /></svg>
      </Button>
      <Button variant="ghost" onclick={() => go(last)} disabled={ply === last} aria-label="Fin" title="Fin (Fin)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M12.5 3v10M3.5 3.5 9.5 8l-6 4.5z" /></svg>
      </Button>
      <span class="ply tabular" aria-live="polite">
        {#if ply === 0}
          Départ
        {:else}
          {Math.floor((ply - 1 + (blackStarts ? 1 : 0)) / 2) + firstMoveNumber}{(ply + (blackStarts ? 1 : 0)) % 2 === 1 ? "." : "…"}
          {figurine(current?.san ?? "")}
        {/if}
      </span>
      <Button variant="ghost" onclick={flip} aria-label="Retourner l'échiquier" title="Retourner l'échiquier (F)">
        <svg viewBox="0 0 16 16" aria-hidden="true" class="stroke"><path d="M5 2.5v10.5M2.5 10.5 5 13l2.5-2.5M11 13.5V3M8.5 5.5 11 3l2.5 2.5" /></svg>
      </Button>
    </div>
  </div>

  <aside class="panel">
    {#if onback || position}
      <nav class="game-nav" aria-label="Parties">
        {#if onback}
          <Button variant="ghost" compact onclick={onback} title="Retour à la liste (Échap)">
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10 3.5 5.5 8l4.5 4.5" /></svg>
            Parties
          </Button>
        {/if}
        {#if position}
          <span class="game-pos tabular muted" class:loading>Partie {fmt(position.index + 1)} sur {fmt(position.total)}</span>
          <Button variant="ghost" compact onclick={onprevgame} disabled={!hasPrev} aria-label="Partie précédente" title="Partie précédente (Page↑)">
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 10 8 5.5l4.5 4.5" /></svg>
          </Button>
          <Button variant="ghost" compact onclick={onnextgame} disabled={!hasNext} aria-label="Partie suivante" title="Partie suivante (Page↓)">
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 6 8 10.5 12.5 6" /></svg>
          </Button>
        {/if}
      </nav>
    {/if}
    <header class="players">
      <div class="player">
        <span class="swatch white" aria-hidden="true"></span>
        <span class="name">{h.white}</span>
        <span class="elo tabular">{elo(h.whiteElo)}</span>
      </div>
      <div class="player">
        <span class="swatch black" aria-hidden="true"></span>
        <span class="name">{h.black}</span>
        <span class="elo tabular">{elo(h.blackElo)}</span>
      </div>
      <p class="event muted">
        {[h.event, h.round && h.round !== "?" ? `ronde ${h.round}` : "", h.date.replace(/\.\?\?/g, "")]
          .filter((s) => s && s !== "?")
          .join(", ")}
      </p>
    </header>

    <ol class="moves" bind:this={moveList} aria-label="Coups de la partie">
      {#each rows as r (r.number)}
        <li class="row">
          <span class="num tabular">{r.number}.</span>
          {#each [r.white, r.black] as p, side (side)}
            {#if p === null}
              <span class="move empty">{side === 0 ? "…" : ""}</span>
            {:else}
              <button class="move" class:current={p === ply} onclick={() => go(p)}>
                {figurine(game.moves[p - 1].san)}
              </button>
            {/if}
          {/each}
        </li>
      {/each}
      {#if h.result && h.result !== "*"}
        <li class="result tabular">{resultText(h.result)}</li>
      {/if}
      {#if last === 0}
        <li class="muted empty-game">Aucun coup enregistré pour cette partie.</li>
      {/if}
    </ol>

    <footer class="source">
      {@render footer?.()}
      <label class="pieces">
        Figurines
        <select
          value={settings.pieceSet}
          onchange={(e) => ((settings.pieceSet = e.currentTarget.value as PieceSetId), saveSettings())}
        >
          {#each Object.entries(pieceSets) as [id, set] (id)}
            <option value={id}>{set.name}</option>
          {/each}
        </select>
      </label>
      <p class="muted keys">
        <kbd>←</kbd> <kbd>→</kbd> coup par coup, <kbd>↑</kbd> <kbd>↓</kbd> début et fin, <kbd>F</kbd> retourner{#if position},
          <kbd>Page↑</kbd> <kbd>Page↓</kbd> partie précédente ou suivante{/if}{#if onback}, <kbd>Échap</kbd> liste{/if}.
        Clic droit pour annoter.
      </p>
    </footer>
  </aside>
</div>

<style>
  /* La vue remplit son conteneur ; l'échiquier se dimensionne sur elle (unités cq*). */
  .viewer {
    --panel-w: 340px;
    container-type: size;
    display: grid;
    grid-template-columns: minmax(0, auto) var(--panel-w);
    justify-content: center;
    gap: var(--space-6);
    height: 100%;
    padding: var(--space-6);
  }

  /* L'échiquier prend toute la hauteur disponible, sans dépasser la largeur. */
  .board-col {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-height: 0;
  }
  .board-wrap {
    width: min(
      calc(100cqh - 2 * var(--space-6) - var(--control-h) - var(--space-2)),
      calc(100cqw - var(--panel-w) - 3 * var(--space-6))
    );
  }

  .controls {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }
  .controls svg {
    width: 16px;
    height: 16px;
    fill: currentColor;
  }
  .controls svg path {
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .controls svg.stroke {
    fill: none;
  }
  .ply {
    flex: 1;
    text-align: center;
    color: var(--text-secondary);
    font-size: var(--text-md);
  }

  .panel {
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-lg);
    overflow: hidden;
  }

  .game-nav {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    padding: var(--space-2) var(--space-2) 0;
  }
  .game-nav svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .game-pos {
    flex: 1;
    text-align: right;
    font-size: var(--text-xs);
  }
  .game-pos.loading {
    opacity: 0.5;
  }
  .players {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    padding: var(--space-4);
    border-bottom: 1px solid var(--border-subtle);
  }
  .player {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-lg);
    font-weight: var(--weight-semibold);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .elo {
    color: var(--text-muted);
    font-size: var(--text-sm);
    font-weight: var(--weight-regular);
  }
  .swatch {
    width: 10px;
    height: 10px;
    flex: none;
    border-radius: var(--radius-full);
    border: 1px solid var(--stat-border);
  }
  .swatch.white {
    background: var(--stat-white);
  }
  .swatch.black {
    background: var(--stat-black);
  }
  .event {
    margin-top: var(--space-1);
    font-size: var(--text-xs);
  }

  .moves {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: var(--space-2) 0;
    overflow-y: auto;
    list-style: none;
    font-size: var(--text-md);
  }
  .row {
    display: grid;
    grid-template-columns: 3.25rem 1fr 1fr;
    align-items: center;
  }
  .row:nth-child(even) {
    background: var(--bg-app);
  }
  .num {
    padding-right: var(--space-2);
    text-align: right;
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  .move {
    height: var(--row-h);
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    text-align: left;
    color: var(--text-primary);
    cursor: pointer;
    font-family: var(--font-sans), "Segoe UI Symbol";
  }
  .move:hover {
    background: var(--bg-hover);
  }
  .move.current {
    background: var(--bg-selected);
    font-weight: var(--weight-semibold);
  }
  .move.empty {
    display: flex;
    align-items: center;
    color: var(--text-muted);
    cursor: default;
  }
  .result {
    padding: var(--space-2) var(--space-4);
    text-align: center;
    font-weight: var(--weight-semibold);
  }
  .empty-game {
    padding: var(--space-4);
  }

  .pieces {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-secondary);
  }
  .pieces select {
    height: var(--control-h-sm);
    padding: 0 var(--space-1);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    color: var(--text-primary);
    font-size: var(--text-xs);
  }
  .source {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    border-top: 1px solid var(--border-subtle);
    font-size: var(--text-xs);
  }
  .keys {
    line-height: 1.9;
  }

  @media (max-width: 760px) {
    .viewer {
      container-type: inline-size;
      grid-template-columns: minmax(0, 1fr);
      height: auto;
      padding: var(--space-4);
    }
    .board-wrap {
      width: 100%;
    }
    .panel {
      max-height: 60vh;
    }
  }
</style>
