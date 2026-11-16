<script lang="ts">
  // Panneau Échiquier : l'échiquier, à la plus grande taille que permet le panneau,
  // et les boutons de navigation dans la partie.
  // Molette sur l'échiquier : vers le bas coup suivant, vers le haut coup précédent.
  import Board from "$lib/components/board/Board.svelte";
  import { settings } from "$lib/settings.svelte";
  import { commentShapes, figurine, givesCheck } from "$lib/chess/notation";
  import { STARTING_FEN } from "$lib/chess/board";
  import type { GameSession } from "$lib/game/session.svelte";

  let { session }: { session: GameSession } = $props();

  const node = $derived(session.node);
  const shapes = $derived(
    commentShapes(node ? [...(node.commentsBefore ?? []), ...(node.commentsAfter ?? [])] : []),
  );
  const ply = $derived(
    !node || session.current === 0 ? "Départ" : `${node.number}${node.white ? "." : "…"} ${figurine(node.san)}`,
  );

  // Les petits défilements (pavé tactile) s'accumulent jusqu'à un cran.
  let boardWrap: HTMLDivElement;
  let wheelAcc = 0;
  $effect(() => {
    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey) return; // zoom du navigateur
      e.preventDefault();
      const delta = e.deltaMode === 0 ? e.deltaY : e.deltaY * 50;
      wheelAcc = Math.abs(delta) >= 50 ? delta : wheelAcc + delta;
      if (Math.abs(wheelAcc) >= 50) {
        if (wheelAcc > 0) session.forward();
        else session.back();
        wheelAcc = 0;
      }
    };
    boardWrap.addEventListener("wheel", onWheel, { passive: false });
    return () => boardWrap.removeEventListener("wheel", onWheel);
  });
</script>

<section class="board-panel" aria-label="Échiquier">
  <div class="fit">
    <div class="board-wrap" bind:this={boardWrap}>
      <Board
        fen={node?.fen ?? STARTING_FEN}
        pieceSet={settings.pieceSet}
        coordinates={settings.coordinates}
        animate={settings.animate}
        orientation={session.orientation}
        lastMove={!node || session.current === 0 ? null : node.uci}
        check={!!node && givesCheck(node.san)}
        arrows={shapes.arrows}
        circles={shapes.circles}
        label="Échiquier, {!node || session.current === 0 ? 'position de départ' : `après ${node.san}`}"
      />
    </div>
  </div>

  <div class="controls" role="toolbar" aria-label="Navigation dans la partie">
    <button class="nav" onclick={session.start} disabled={session.atStart} aria-label="Début" title="Début (Origine)">
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 3v10M12.5 3.5 6.5 8l6 4.5z" /></svg>
    </button>
    <button class="nav" onclick={session.back} disabled={session.atStart} aria-label="Coup précédent" title="Coup précédent (←)">
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10.5 3.5 4.5 8l6 4.5z" /></svg>
    </button>
    <span class="ply tabular" aria-live="polite">{ply}</span>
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
    width: min(100cqw, 100cqh);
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
</style>
