<script lang="ts">
  // Vue d'une partie : échiquier, navigation dans l'arbre des coups, notation
  // (variantes, commentaires, NAG) et en-tête.
  // Raccourcis (hors champs de saisie) : ← → coup par coup dans la ligne suivie,
  // ↑ / Origine début de partie, ↓ / Fin fin de la ligne, Maj+↑ / Maj+↓ variante
  // précédente / suivante au même coup, F retourner l'échiquier ; avec une liste :
  // Page↑ Page↓ partie précédente / suivante, Échap retour à la liste.
  import { tick, type Snippet } from "svelte";
  import Board from "$lib/components/board/Board.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import { pieceSets, type PieceSetId } from "$lib/chess/pieces";
  import { saveSettings, settings } from "$lib/settings.svelte";
  import { commentShapes, figurine, givesCheck, splitNags } from "$lib/chess/notation";
  import { endOfLine, lineItems, mainBlocks, visibleComments, type LineItem } from "$lib/chess/tree";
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

  /** Nœud affiché (0 = position de départ). */
  let current = $state(0);
  let orientation = $state<Color>("white");

  // Nouvelle partie : retour à la position de départ (l'orientation est conservée).
  $effect.pre(() => {
    void game;
    current = 0;
  });

  const nodes = $derived(game.nodes);
  const node = $derived(nodes[current] ?? nodes[0]);
  const shapes = $derived(commentShapes([...(node.commentsBefore ?? []), ...(node.commentsAfter ?? [])]));
  const blocks = $derived(mainBlocks(nodes));
  const intro = $derived(visibleComments(nodes[0].commentsAfter));
  const empty = $derived(nodes[0].children.length === 0);
  const atEnd = $derived(node.children.length === 0);

  const go = (n: number | null | undefined) => {
    if (n !== null && n !== undefined && nodes[n]) current = n;
  };
  const back = () => go(node.parent);
  const forward = () => go(node.children[0]);
  const toEnd = () => go(endOfLine(nodes, current));

  /** Variante voisine au même coup (frère précédent ou suivant). */
  function sibling(delta: number) {
    if (node.parent === null) return;
    const siblings = nodes[node.parent].children;
    const i = siblings.indexOf(current) + delta;
    if (i >= 0 && i < siblings.length) current = siblings[i];
  }

  const flip = () => (orientation = orientation === "white" ? "black" : "white");

  // Molette sur l'échiquier : vers le bas coup suivant, vers le haut coup précédent.
  // Les petits défilements (pavé tactile) s'accumulent jusqu'à un cran.
  let boardWrap: HTMLDivElement;
  let wheelAcc = 0;
  $effect(() => {
    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey) return; // zoom du navigateur
      e.preventDefault();
      // Un cran de souris = un coup ; les petits deltas s'additionnent jusqu'à un cran.
      const delta = e.deltaMode === 0 ? e.deltaY : e.deltaY * 50;
      wheelAcc = Math.abs(delta) >= 50 ? delta : wheelAcc + delta;
      if (Math.abs(wheelAcc) >= 50) {
        if (wheelAcc > 0) forward();
        else back();
        wheelAcc = 0;
      }
    };
    boardWrap.addEventListener("wheel", onWheel, { passive: false });
    return () => boardWrap.removeEventListener("wheel", onWheel);
  });

  const hasPrev = $derived(!!onprevgame && !!position && position.index > 0);
  const hasNext = $derived(!!onnextgame && !!position && position.index < position.total - 1);

  function onKeydown(e: KeyboardEvent) {
    const t = e.target;
    if (t instanceof Element && t.closest("input, textarea, select, [contenteditable]")) return;
    if (e.ctrlKey || e.metaKey || e.altKey || e.defaultPrevented) return;
    const key = (e.shiftKey && e.key.startsWith("Arrow") ? "Shift+" : "") + e.key;
    const actions: Record<string, (() => void) | undefined> = {
      ArrowLeft: back,
      ArrowRight: forward,
      ArrowUp: () => go(0),
      ArrowDown: toEnd,
      Home: () => go(0),
      End: toEnd,
      "Shift+ArrowUp": () => sibling(-1),
      "Shift+ArrowDown": () => sibling(1),
      f: flip,
      F: flip,
      PageUp: hasPrev ? onprevgame : undefined,
      PageDown: hasNext ? onnextgame : undefined,
      Escape: onback,
    };
    const action = actions[key];
    if (action) {
      e.preventDefault();
      action();
    }
  }

  // Coup courant surligné et visible dans la notation. Le surlignage est déplacé
  // directement dans le DOM : une partie très commentée peut afficher des dizaines
  // de milliers de coups, que l'on ne veut pas tous réévaluer à chaque déplacement.
  let moveList: HTMLElement;
  $effect(() => {
    const n = current;
    void blocks;
    tick().then(() => {
      moveList?.querySelector(".current")?.classList.remove("current");
      const el = moveList?.querySelector(`[data-n="${n}"]`);
      el?.classList.add("current");
      el?.scrollIntoView({ block: "nearest" });
    });
  });

  const label = (n: number) => figurine(nodes[n].san);
  const items = (start: number): LineItem[] => lineItems(nodes, start);
  const plyLabel = $derived(current === 0 ? "Départ" : `${node.number}${node.white ? "." : "…"} ${label(current)}`);

  const h = $derived(game.header);
  const annotator = $derived(game.tags.find(([k]) => k === "Annotator")?.[1] ?? "");
  const elo = (n: number) => (n > 0 ? String(n) : "");
  const resultText = (r: string) => r.replace("1/2", "½").replace("1/2", "½");
  const fmt = (n: number) => n.toLocaleString("fr-FR");
</script>

<svelte:window onkeydown={onKeydown} />

<!-- Un coup cliquable : figurines, appréciation en couleur, autres symboles. -->
{#snippet move(n: number, prefix: string, cls: string)}
  {@const nags = splitNags(nodes[n].nags)}
  <button class={cls} data-n={n} onclick={() => go(n)}>
    {#if prefix}<span class="mnum tabular">{prefix}</span>{/if}<span class="san">{label(n)}</span
    >{#if nags.move}<span class="nag nag-{nags.move.kind}">{nags.move.symbol}</span>{/if}{#each nags.others as o, i (i)}<span
        class="nag-other"
        title={o.title}>{o.symbol}</span
      >{/each}
  </button>
{/snippet}

<!-- Une variante en texte continu ; les sous-variantes s'imbriquent entre parenthèses. -->
{#snippet line(start: number)}
  {#each items(start) as it, i (i)}
    {#if it.kind === "move"}
      {@render move(it.node, it.prefix, "vmove")}
    {:else if it.kind === "comment"}
      <span class="comment">{it.text}</span>
    {:else}
      <span class="sub">({@render line(it.start)})</span>
    {/if}
  {/each}
{/snippet}

<div class="viewer">
  <div class="board-col">
    <div class="board-wrap" bind:this={boardWrap}>
      <Board
        fen={node.fen}
        pieceSet={settings.pieceSet}
        {orientation}
        lastMove={current === 0 ? null : node.uci}
        check={givesCheck(node.san)}
        arrows={shapes.arrows}
        circles={shapes.circles}
        label="Échiquier, {current === 0 ? 'position de départ' : `après ${node.san}`}"
      />
    </div>

    <div class="controls" role="toolbar" aria-label="Navigation dans la partie">
      <Button variant="ghost" onclick={() => go(0)} disabled={current === 0} aria-label="Début" title="Début (Origine)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 3v10M12.5 3.5 6.5 8l6 4.5z" /></svg>
      </Button>
      <Button variant="ghost" onclick={back} disabled={current === 0} aria-label="Coup précédent" title="Coup précédent (←)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10.5 3.5 4.5 8l6 4.5z" /></svg>
      </Button>
      <Button variant="ghost" onclick={forward} disabled={atEnd} aria-label="Coup suivant" title="Coup suivant (→)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 3.5 11.5 8l-6 4.5z" /></svg>
      </Button>
      <Button variant="ghost" onclick={toEnd} disabled={atEnd} aria-label="Fin de la ligne" title="Fin de la ligne (Fin)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M12.5 3v10M3.5 3.5 9.5 8l-6 4.5z" /></svg>
      </Button>
      <span class="ply tabular" aria-live="polite">{plyLabel}</span>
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
      {#if annotator}<p class="event muted">Commentaires : {annotator}</p>{/if}
    </header>

    <div class="moves" bind:this={moveList} role="region" aria-label="Coups de la partie">
      {#each intro as c, i (i)}
        <p class="intro comment">{c}</p>
      {/each}
      {#each blocks as b, i (i)}
        {#if b.kind === "row"}
          <div class="row">
            <span class="num tabular">{b.number}.</span>
            {#each [b.white, b.black] as n, side (side)}
              {#if n === null}
                <span class="move empty">{side === 0 ? "…" : ""}</span>
              {:else}
                {@render move(n, "", "move")}
              {/if}
            {/each}
          </div>
        {:else}
          <div class="break">
            {#each b.comments as c, j (j)}
              <p class="comment">{c}</p>
            {/each}
            {#each b.variations as v (v)}
              <p class="variation">{@render line(v)}</p>
            {/each}
          </div>
        {/if}
      {/each}
      {#if h.result && h.result !== "*"}
        <p class="result tabular">{resultText(h.result)}</p>
      {/if}
      {#if empty}
        <p class="muted empty-game">Aucun coup enregistré pour cette partie.</p>
      {/if}
    </div>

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
        <kbd>←</kbd> <kbd>→</kbd> coup par coup, <kbd>↑</kbd> <kbd>↓</kbd> début et fin, <kbd>Maj</kbd>+<kbd>↑</kbd>
        <kbd>↓</kbd> autre variante, <kbd>F</kbd> retourner{#if position},
          <kbd>Page↑</kbd> <kbd>Page↓</kbd> partie précédente ou suivante{/if}{#if onback}, <kbd>Échap</kbd> liste{/if}.
        Molette sur l'échiquier pour avancer ou reculer, clic droit pour annoter.
      </p>
    </footer>
  </aside>
</div>

<style>
  /* La vue remplit son conteneur ; l'échiquier se dimensionne sur elle (unités cq*). */
  .viewer {
    --panel-w: 400px;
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
    content-visibility: auto;
    contain-intrinsic-size: auto var(--row-h);
    display: grid;
    grid-template-columns: 3.25rem 1fr 1fr;
    align-items: center;
  }
  .num {
    padding-right: var(--space-2);
    text-align: right;
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  .move,
  .vmove {
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-primary);
    cursor: pointer;
    font-family: var(--font-sans), "Segoe UI Symbol";
    white-space: nowrap;
  }
  .move {
    height: var(--row-h);
    padding: 0 var(--space-2);
    text-align: left;
  }
  .move:hover,
  .vmove:hover {
    background: var(--bg-hover);
  }
  /* Seul le fond change : une graisse différente élargirait le texte et forcerait
     la remise en page de toute la notation. */
  .move:global(.current),
  .vmove:global(.current) {
    background: var(--bg-selected);
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  .move.empty {
    display: flex;
    align-items: center;
    color: var(--text-muted);
    cursor: default;
  }

  /* Coupure de la grille : commentaires et variantes en pleine largeur. */
  .break {
    /* Blocs hors de la vue ignorés par la mise en page (parties très commentées). */
    content-visibility: auto;
    contain-intrinsic-size: auto 120px;
    display: flex;
    flex-direction: column;
    gap: var(--space-1-5);
    padding: var(--space-2) var(--space-3) var(--space-2) var(--space-4);
    border-left: 2px solid var(--border);
    margin: var(--space-1) 0 var(--space-1) var(--space-4);
    font-size: var(--text-sm);
    line-height: 1.6;
  }
  /* Dans une variante : coups en couleur de texte, commentaires en retrait visuel. */
  .variation {
    color: var(--text-primary);
  }
  .vmove {
    padding: 0 var(--space-0-5);
    color: inherit;
    font-size: inherit;
    font-weight: var(--weight-medium);
    line-height: inherit;
  }
  .variation .comment {
    color: var(--text-secondary);
  }
  .mnum {
    margin-right: var(--space-0-5);
    color: var(--text-muted);
  }
  .sub {
    color: var(--text-muted);
  }
  .comment {
    color: var(--text-primary);
    margin: 0 var(--space-0-5);
  }
  p.comment {
    margin: 0;
  }
  .intro {
    padding: var(--space-2) var(--space-4);
    font-size: var(--text-sm);
    line-height: 1.6;
  }

  /* Appréciations : couleurs du design system. */
  .nag {
    margin-left: 1px;
    font-weight: var(--weight-bold);
  }
  .nag-good { color: var(--nag-good); }
  .nag-mistake { color: var(--nag-mistake); }
  .nag-brilliant { color: var(--nag-brilliant); }
  .nag-blunder { color: var(--nag-blunder); }
  .nag-interesting { color: var(--nag-interesting); }
  .nag-dubious { color: var(--nag-dubious); }
  .nag-other {
    margin-left: 3px;
    color: var(--text-secondary);
    font-family: "Segoe UI Symbol", var(--font-sans);
  }
  .result {
    margin: 0;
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
