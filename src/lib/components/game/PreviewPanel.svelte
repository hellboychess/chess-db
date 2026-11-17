<script lang="ts">
  // Aperçu de la partie sélectionnée dans la liste : petit échiquier qui parcourt
  // la ligne principale (sans variantes), à la molette ou avec les petits boutons.
  // Le clavier reste à la liste ; Entrée y ouvre la partie dans sa fenêtre.
  import Board from "$lib/components/board/Board.svelte";
  import { settings } from "$lib/settings.svelte";
  import { figurine } from "$lib/chess/notation";
  import { STARTING_FEN } from "$lib/chess/board";
  import { lineFrom } from "$lib/chess/tree";
  import type { Game } from "$lib/chess/types";

  type Props = {
    game: Game | null;
    /** Message à la place de la partie (chargement, erreur, liste vide). */
    message?: string;
    onopen?: () => void;
  };
  let { game, message = "", onopen }: Props = $props();

  /** Nœuds de la ligne principale, position de départ comprise. */
  const line = $derived(game ? [0, ...lineFrom(game.nodes, 0).filter((n) => n !== 0)] : [0]);
  let ply = $state(0);
  $effect.pre(() => {
    void game;
    ply = 0;
  });
  const node = $derived(game?.nodes[line[ply]] ?? null);
  const go = (p: number) => (ply = Math.max(0, Math.min(line.length - 1, p)));

  let wrap: HTMLDivElement;
  let acc = 0;
  $effect(() => {
    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey) return;
      e.preventDefault();
      const delta = e.deltaMode === 0 ? e.deltaY : e.deltaY * 50;
      acc = Math.abs(delta) >= 50 ? delta : acc + delta;
      if (Math.abs(acc) >= 50) {
        go(ply + (acc > 0 ? 1 : -1));
        acc = 0;
      }
    };
    wrap.addEventListener("wheel", onWheel, { passive: false });
    return () => wrap.removeEventListener("wheel", onWheel);
  });

  const label = $derived(
    !node || ply === 0 ? "Départ" : `${node.number}${node.white ? "." : "…"} ${figurine(node.san)}`,
  );
  const known = (s: string) => (s && s !== "?" ? s : "");
  const elo = (n: number) => (n > 0 ? ` ${n}` : "");
  const result = (r: string) => (r === "*" ? "" : r.replace("1/2-1/2", "½-½"));
</script>

<section class="preview" aria-label="Aperçu de la partie">
  <div class="board" bind:this={wrap}>
    <Board
      fen={node?.fen ?? STARTING_FEN}
      lastMove={!node || ply === 0 ? null : node.uci}
      pieceSet={settings.pieceSet}
      coordinates={settings.coordinates}
      animate={settings.pieceDuration > 0}
      drawable={false}
      label="Aperçu, {label}"
    />
  </div>

  <div class="nav" role="toolbar" aria-label="Parcourir l'aperçu">
    <button onclick={() => go(0)} disabled={ply === 0} aria-label="Début" title="Début">
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 3v10M12.5 3.5 6.5 8l6 4.5z" /></svg>
    </button>
    <button onclick={() => go(ply - 1)} disabled={ply === 0} aria-label="Coup précédent" title="Coup précédent (molette vers le haut)">
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10.5 3.5 4.5 8l6 4.5z" /></svg>
    </button>
    <span class="ply tabular" aria-live="polite">{label}</span>
    <button onclick={() => go(ply + 1)} disabled={ply >= line.length - 1} aria-label="Coup suivant" title="Coup suivant (molette vers le bas)">
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 3.5 11.5 8l-6 4.5z" /></svg>
    </button>
    <button onclick={() => go(line.length - 1)} disabled={ply >= line.length - 1} aria-label="Fin" title="Fin">
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M12.5 3v10M3.5 3.5 9.5 8l-6 4.5z" /></svg>
    </button>
  </div>

  {#if message}
    <p class="message muted">{message}</p>
  {:else if game}
    {@const h = game.header}
    <dl class="header">
      <dt><span class="swatch white" aria-hidden="true"></span><span class="visually-hidden">Blancs</span></dt>
      <dd>{known(h.white) || "Inconnu"}<span class="muted tabular">{elo(h.whiteElo)}</span></dd>
      <dt><span class="swatch black" aria-hidden="true"></span><span class="visually-hidden">Noirs</span></dt>
      <dd>{known(h.black) || "Inconnu"}<span class="muted tabular">{elo(h.blackElo)}</span></dd>
    </dl>
    <p class="event muted">
      {[result(h.result), known(h.event), known(h.date.replace(/\.\?\?/g, "")), h.eco].filter(Boolean).join(" · ")}
    </p>
    <button class="open" onclick={onopen}>Ouvrir la partie <kbd>Entrée</kbd></button>
  {/if}
</section>

<style>
  .preview {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    height: 100%;
    padding: var(--space-3);
    overflow-y: auto;
    background: var(--bg-surface);
  }
  .board {
    flex: none;
  }
  .nav {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-0-5);
  }
  .nav button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 22px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .nav button:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
  }
  .nav button:disabled {
    color: var(--text-disabled);
    cursor: default;
  }
  .nav svg {
    width: 12px;
    height: 12px;
    fill: currentColor;
  }
  .nav svg path {
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linejoin: round;
  }
  .ply {
    min-width: 6.5rem;
    text-align: center;
    color: var(--text-secondary);
    font-family: var(--font-sans), "Segoe UI Symbol";
    font-size: var(--text-sm);
  }
  .header {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: center;
    gap: var(--space-0-5) var(--space-2);
    margin: var(--space-1) 0 0;
    font-weight: var(--weight-semibold);
  }
  .header dd {
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .header dd .muted {
    font-weight: var(--weight-regular);
  }
  .swatch {
    display: block;
    width: 9px;
    height: 9px;
    border: 1px solid var(--stat-border);
    border-radius: var(--radius-full);
  }
  .swatch.white {
    background: var(--stat-white);
  }
  .swatch.black {
    background: var(--stat-black);
  }
  .event {
    font-size: var(--text-xs);
  }
  .open {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    height: var(--control-h-sm);
    padding: 0 var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    color: var(--text-primary);
    font-size: var(--text-xs);
    cursor: pointer;
  }
  .open:hover {
    border-color: var(--border-strong);
  }
  .message {
    padding: var(--space-2) 0;
    font-size: var(--text-sm);
    text-align: center;
  }
</style>
