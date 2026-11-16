<script lang="ts">
  // Visionneuse : une partie sur l'échiquier, navigation au clavier et liste des coups.
  // `/viewer?id=N` ouvre la partie N (numéro interne, à partir de 0) ; sans paramètre,
  // la première partie de la base, ou la partie de démonstration si la base est vide.
  import { page } from "$app/state";
  import { onMount, tick } from "svelte";
  import { getDatabaseInfo, getGame, inTauri } from "$lib/api";
  import Board from "$lib/components/board/Board.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Input from "$lib/components/ui/Input.svelte";
  import { figurine, givesCheck } from "$lib/chess/notation";
  import type { Color } from "$lib/chess/board";
  import type { Game } from "$lib/chess/types";
  import demoGame from "$lib/chess/demo-game.json";

  let game = $state<Game>(demoGame as Game);
  let isDemo = $state(true);
  let ply = $state(0);
  let orientation = $state<Color>("white");
  let gameId = $state("0");
  let loadError = $state("");
  let loading = $state(false);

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

  function onKeydown(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (t.closest("input, textarea, select, [contenteditable]") || e.ctrlKey || e.metaKey || e.altKey) return;
    const actions: Record<string, () => void> = {
      ArrowLeft: () => go(ply - 1),
      ArrowRight: () => go(ply + 1),
      ArrowUp: () => go(0),
      ArrowDown: () => go(last),
      Home: () => go(0),
      End: () => go(last),
      f: flip,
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

  async function openGame(id: number) {
    loading = true;
    loadError = "";
    try {
      game = await getGame(id);
      gameId = String(id + 1);
      isDemo = false;
      ply = 0;
    } catch (e) {
      loadError = String(e);
    } finally {
      loading = false;
    }
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    const id = Number(gameId) - 1;
    if (!Number.isInteger(id) || id < 0) {
      loadError = "Saisissez un numéro de partie (1, 2, 3…).";
      return;
    }
    openGame(id);
  }

  onMount(async () => {
    const requested = Number(page.url.searchParams.get("id") ?? NaN);
    if (Number.isInteger(requested) && requested >= 0) {
      await openGame(requested);
      return;
    }
    if (!inTauri) return;
    try {
      const info = await getDatabaseInfo();
      if (info.games > 0) await openGame(0);
    } catch {
      /* base indisponible : on garde la partie de démonstration */
    }
  });

  const h = $derived(game.header);
  const elo = (n: number) => (n > 0 ? String(n) : "");
  const resultText = (r: string) => r.replace("1/2", "½").replace("1/2", "½");
</script>

<svelte:window onkeydown={onKeydown} />

<div class="viewer">
  <div class="board-col">
    <div class="board-wrap">
      <Board
        {fen}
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
    <nav class="back"><a href="/">Retour aux parties</a></nav>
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
      {#if inTauri}
        <form class="open" onsubmit={submit}>
          <label for="game-id">Partie n°</label>
          <Input id="game-id" compact inputmode="numeric" bind:value={gameId} />
          <Button compact type="submit" disabled={loading}>Ouvrir</Button>
        </form>
        {#if loadError}<p class="error">{loadError}</p>{/if}
      {/if}
      {#if isDemo}
        <p class="muted">Partie de démonstration{inTauri ? " : la base est vide." : "."}</p>
      {/if}
      <p class="muted keys">
        <kbd>←</kbd> <kbd>→</kbd> coup par coup, <kbd>↑</kbd> <kbd>↓</kbd> début et fin, <kbd>F</kbd> retourner.
        Clic droit pour annoter.
      </p>
    </footer>
  </aside>
</div>

<style>
  .viewer {
    --panel-w: 340px;
    display: grid;
    grid-template-columns: minmax(0, auto) var(--panel-w);
    justify-content: center;
    gap: var(--space-6);
    height: 100vh;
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
    width: min(calc(100vh - 2 * var(--space-6) - var(--control-h) - var(--space-2)), calc(100vw - var(--panel-w) - 3 * var(--space-6)));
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

  .back {
    padding: var(--space-2) var(--space-4) 0;
    font-size: var(--text-sm);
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

  .source {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    border-top: 1px solid var(--border-subtle);
    font-size: var(--text-xs);
  }
  .open {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .open :global(.input) {
    width: 6rem;
  }
  .error {
    color: var(--danger);
  }
  .keys {
    line-height: 1.9;
  }

  @media (max-width: 760px) {
    .viewer {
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
