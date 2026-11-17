<script lang="ts">
  // Panneau Échiquier : l'échiquier jouable, à la plus grande taille que permet
  // le panneau, et les boutons de navigation dans la partie.
  // Molette sur l'échiquier : vers le bas coup suivant, vers le haut coup précédent.
  // Quand le coup suivant a des variantes, un menu les propose : la molette ou
  // ↑ ↓ choisissent, un clic, Entrée ou → jouent, ← ou Échap referment.
  import Board from "$lib/components/board/Board.svelte";
  import { figurineStyle, settings } from "$lib/settings.svelte";
  import Signs from "./Signs.svelte";
  import { legalMoves } from "$lib/api";
  import { commentShapes, givesCheck, moveParts } from "$lib/chess/notation";
  import { STARTING_FEN } from "$lib/chess/board";
  import type { PositionMoves } from "$lib/chess/types";
  import type { GameSession } from "$lib/game/session.svelte";

  let { session }: { session: GameSession } = $props();

  const node = $derived(session.node);
  const fen = $derived(node?.fen ?? STARTING_FEN);
  const shapes = $derived(
    commentShapes(node ? [...(node.commentsBefore ?? []), ...(node.commentsAfter ?? [])] : []),
  );
  const moveLabel = (n: number) => {
    const m = session.nodes[n];
    return moveParts(m.number, m.white, m.san, figurineStyle());
  };
  const ply = $derived(!node || session.current === 0 ? [{ text: "Départ" }] : moveLabel(session.current));

  // --- Coups légaux de la position affichée (calculés côté Rust, gardés en cache) ---
  let position = $state<PositionMoves | null>(null);
  const cache = new Map<string, PositionMoves>();
  let request = 0;
  $effect(() => {
    const f = fen;
    const hit = cache.get(f);
    if (hit) {
      position = hit;
      return;
    }
    position = null;
    const n = ++request;
    legalMoves(f)
      .then((p) => {
        if (cache.size > 200) cache.clear();
        cache.set(f, p);
        if (n === request) position = p;
      })
      .catch(() => n === request && (position = { fen: f, moves: [] }));
  });

  // --- Molette ---
  let boardWrap: HTMLDivElement;
  let wheelAcc = 0;
  $effect(() => {
    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey) return; // zoom du navigateur
      e.preventDefault();
      // Un cran de souris = un coup ; les petits deltas (pavé tactile) s'additionnent.
      const delta = e.deltaMode === 0 ? e.deltaY : e.deltaY * 50;
      wheelAcc = Math.abs(delta) >= 50 ? delta : wheelAcc + delta;
      if (Math.abs(wheelAcc) < 50) return;
      const down = wheelAcc > 0;
      wheelAcc = 0;
      const c = session.choice;
      if (c) {
        // Menu ouvert : la molette parcourt les variantes ; vers le haut depuis la première, il se referme.
        if (!down && c.index === 0) session.cancelChoice();
        else session.moveChoice(down ? 1 : -1);
      } else if (down) session.forward();
      else session.back();
    };
    boardWrap.addEventListener("wheel", onWheel, { passive: false });
    return () => boardWrap.removeEventListener("wheel", onWheel);
  });
</script>

<section class="board-panel" aria-label="Échiquier">
  <div class="fit">
    <div class="board-wrap" bind:this={boardWrap}>
      <Board
        {fen}
        pieceSet={settings.pieceSet}
        coordinates={settings.coordinates}
        animate={settings.pieceDuration > 0}
        orientation={session.orientation}
        lastMove={!node || session.current === 0 ? null : node.uci}
        check={!!node && givesCheck(node.san)}
        arrows={shapes.arrows}
        circles={shapes.circles}
        moves={session.game && position?.fen === fen ? position.moves : null}
        onmove={(m) => session.play(m)}
        onundo={session.undo}
        label="Échiquier, {!node || session.current === 0 ? 'position de départ' : `après ${node.san}`}"
      />

      {#if session.choice}
        {@const c = session.choice}
        <div class="choice" role="listbox" aria-label="Variantes">
          {#each c.options as n, i (n)}
            <!-- Clavier : ↑ ↓ Entrée gérés par la fenêtre (le focus reste où il est). -->
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <div
              id="choice-{i}"
              role="option"
              tabindex="-1"
              aria-selected={i === c.index}
              class="option"
              class:active={i === c.index}
              onclick={() => session.confirm(i)}
              onpointerenter={() => session.moveChoice(i - c.index)}
            >
              <span class="san"><Signs parts={moveLabel(n)} /></span>
              {#if i === 0}<span class="tag">suite</span>{/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </div>

  <div class="controls" role="toolbar" aria-label="Navigation dans la partie">
    <button class="nav" onclick={session.start} disabled={session.atStart} aria-label="Début" title="Début (Origine)">
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 3v10M12.5 3.5 6.5 8l6 4.5z" /></svg>
    </button>
    <button class="nav" onclick={session.back} disabled={session.atStart} aria-label="Coup précédent" title="Coup précédent (←)">
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10.5 3.5 4.5 8l6 4.5z" /></svg>
    </button>
    <span class="ply tabular" aria-live="polite">
      <Signs parts={ply} />{#if position?.end && position.fen === fen}<span class="end">{" · "}{position.end}</span>{/if}
    </span>
    <button class="nav" onclick={session.forward} disabled={session.atEnd} aria-label="Coup suivant" title="Coup suivant (→)">
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 3.5 11.5 8l-6 4.5z" /></svg>
    </button>
    <button class="nav" onclick={session.end} disabled={session.atEnd} aria-label="Fin de la ligne" title="Fin de la ligne (Fin)">
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M12.5 3v10M3.5 3.5 9.5 8l-6 4.5z" /></svg>
    </button>
  </div>
</section>

<style>
  .board-panel {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
    padding: var(--space-2) var(--space-2) var(--space-1);
  }

  /* L'échiquier prend le plus grand carré qui tient dans la zone. */
  .fit {
    flex: 1;
    min-height: 0;
    container-type: size;
    display: flex;
    justify-content: center;
    align-items: flex-start;
  }
  .board-wrap {
    position: relative;
    width: min(100cqw, 100cqh);
  }

  /* Menu des variantes, au centre de l'échiquier. */
  .choice {
    position: absolute;
    top: 50%;
    left: 50%;
    z-index: var(--z-dropdown);
    min-width: 9rem;
    max-height: 70%;
    overflow-y: auto;
    padding: var(--space-1);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    box-shadow: var(--shadow-lg);
    transform: translate(-50%, -50%);
  }
  .option {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    height: 28px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    font-family: var(--font-sans), "Segoe UI Symbol";
    font-size: var(--text-md);
    cursor: pointer;
  }
  .option.active {
    background: var(--accent-solid);
    color: var(--text-on-accent);
  }
  .tag {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .option.active .tag {
    color: inherit;
  }

  .controls {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-0-5);
    height: var(--control-h);
    flex: none;
  }
  .nav {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: var(--control-h-sm);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .nav:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
  }
  .nav:disabled {
    color: var(--text-disabled);
    cursor: default;
  }
  .nav svg {
    width: 14px;
    height: 14px;
    fill: currentColor;
  }
  .nav svg path {
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .ply {
    min-width: 7.5rem;
    text-align: center;
    color: var(--text-secondary);
    font-size: var(--text-sm);
  }
  .end {
    color: var(--text-primary);
    font-weight: var(--weight-semibold);
  }
</style>
