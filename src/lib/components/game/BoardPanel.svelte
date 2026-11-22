<script lang="ts" module>
  /** Hauteur d'un bandeau de joueur (au-dessus et au-dessous de l'échiquier), en px. */
  export const PLAYER_H = 30;
  /** Largeur réservée à droite de l'échiquier pour la jauge d'évaluation : 14 px d'écart avec l'échiquier, 18 px de jauge, 8 px après. */
  export const GAUGE_W = 40;
</script>

<script lang="ts">
  // Panneau Échiquier, façon lichess : l'échiquier jouable, à la plus grande taille
  // que permet le panneau, les joueurs au-dessus et au-dessous (celui qui a les
  // Noirs en haut quand l'échiquier est à l'endroit ; ils suivent le retournement),
  // la jauge d'évaluation du moteur à droite, et les boutons de navigation.
  // Molette sur l'échiquier : vers le bas coup suivant, vers le haut coup précédent.
  // Quand le coup suivant a des variantes, un menu les propose :
  // ↑ ↓ choisissent, un clic, Entrée ou → jouent, ← ou Échap referment. Molette
  // vers le bas : la suite sous la souris, sinon la suite principale ; vers le
  // haut : le menu se referme.
  import Board, { type Arrow } from "$lib/components/board/Board.svelte";
  import { figurineStyle, settings } from "$lib/settings.svelte";
  import Signs from "./Signs.svelte";
  import EvalGauge from "./EvalGauge.svelte";
  import type { BoardGlyph } from "$lib/chess/glyphs";
  import { heumasRank, legalMoves } from "$lib/api";
  import { playSound, preloadSounds, soundOf } from "$lib/sound";
  import { commentShapes, endText, givesCheck, moveParts } from "$lib/chess/notation";
  import { t } from "$lib/i18n/index.svelte";
  import { STARTING_FEN } from "$lib/chess/board";
  import type { EngineScore, GameHeader, PositionMoves } from "$lib/chess/types";
  import type { Color } from "$lib/chess/board";
  import type { GameSession } from "$lib/game/session.svelte";
  import type { Snippet } from "svelte";

  type Props = {
    session: GameSession;
    /** Jauge d'évaluation affichée (moteur en marche). Sa place reste réservée sinon. */
    gauge?: boolean;
    /** Évaluation de la position affichée, du point de vue des Blancs ; `null` : en attente. */
    evaluation?: EngineScore | null;
    /** Évaluation écrite (« +0,35 », « #3 »), pour l'infobulle de la jauge. */
    evaluationLabel?: string;
    /** Sous les boutons de navigation : courbe de l'analyse de la partie. */
    below?: Snippet;
    /** Flèches ajoutées à celles de la partie (meilleur coup du moteur ou de l'analyse). */
    hints?: Arrow[];
    /** Appréciation du coup affiché (badge sur l'échiquier). */
    appraisal?: BoardGlyph | null;
  };
  let { session, gauge = false, evaluation = null, evaluationLabel = "", below, hints = [], appraisal = null }: Props = $props();

  // --- Joueurs ---
  const known = (s: string) => (s && s !== "?" ? s : "");
  /** Points du joueur `color` d'après le résultat : "1", "0", "½", ou "" (partie en cours, inconnu). */
  function points(result: string, color: Color): string {
    const [w, b] = result.replace(/1\/2/g, "½").split("-");
    if (!b || !["1", "0", "½"].includes(w)) return "";
    return color === "white" ? w : b;
  }
  type Player = { color: Color; name: string; elo: number; points: string };
  function player(h: GameHeader, color: Color): Player {
    // Nouvelle partie, position saisie : leur titre est dans le nom des Blancs.
    const blank = h.id < 0 && !h.black;
    return {
      color,
      name: blank ? "" : known(color === "white" ? h.white : h.black),
      elo: color === "white" ? h.whiteElo : h.blackElo,
      points: blank ? "" : points(h.result, color),
    };
  }
  const header = $derived(session.game?.header ?? null);
  const top = $derived(header ? player(header, session.orientation === "white" ? "black" : "white") : null);
  const bottom = $derived(header ? player(header, session.orientation) : null);

  const node = $derived(session.node);
  const fen = $derived(node?.fen ?? STARTING_FEN);
  const shapes = $derived(
    commentShapes(node ? [...(node.commentsBefore ?? []), ...(node.commentsAfter ?? [])] : []),
  );
  const moveLabel = (n: number) => {
    const m = session.nodes[n];
    return moveParts(m.number, m.white, m.san, figurineStyle());
  };
  const ply = $derived(!node || session.current === 0 ? [{ text: t("notation.board.start") }] : moveLabel(session.current));
  const boardLabel = $derived(
    !node || session.current === 0
      ? t("notation.board.atStart", { label: t("notation.board.label") })
      : t("notation.board.afterMove", { label: t("notation.board.label"), san: node.san }),
  );
  const sideName = (c: Color) => t(c === "white" ? "common.white" : "common.black");

  /** Saisie assistée : classement des coups candidats par le moteur intégré Heumas. */
  const heumas = (f: string, moves: string[]) => heumasRank(f, moves, settings.heumasPly).then((r) => r.moves);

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

  // --- Sons des pièces (coup, prise) : seulement quand on avance d'un coup (coup joué, coup suivant) ---
  // Le nœud affiché est l'enfant du précédent : un pas en avant. Rien au chargement
  // d'une partie, en reculant, ni en sautant plus loin (clic dans la notation).
  let shownGame: unknown = null;
  let shownNode = 0;
  $effect(() => {
    const c = session.current;
    const g = session.game;
    const n = session.nodes[c];
    const stepped = shownGame !== null && g !== null && c > 0 && n?.parent === shownNode;
    shownGame = g;
    shownNode = c;
    if (stepped) void playSound(soundOf(n.san));
  });
  preloadSounds();

  // --- Molette ---
  let boardWrap: HTMLDivElement;
  let wheelAcc = 0;
  /** Suite du menu des variantes sous la souris (`null` : aucune). */
  let hovered: number | null = null;
  // Menu refermé (clavier, clic) : ses suites ont disparu sans « pointerleave ».
  $effect(() => {
    if (!session.choice) hovered = null;
  });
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
        // Menu ouvert : un cran vers le bas joue la suite sous la souris, sinon la
        // suite principale (en haut de la liste) ; vers le haut, il se referme.
        if (down) session.confirm(hovered ?? 0);
        else session.cancelChoice();
        hovered = null;
      } else if (down) session.forward();
      else session.back();
    };
    boardWrap.addEventListener("wheel", onWheel, { passive: false });
    return () => boardWrap.removeEventListener("wheel", onWheel);
  });
</script>

{#snippet playerBar(p: Player | null, where: "top" | "bottom")}
  <div
    class="player {where}"
    aria-label={p ? t("notation.player.label", { side: sideName(p.color), name: p.name || t("notation.player.unknown") }) : undefined}
  >
    {#if p}
      <span class="side {p.color}" aria-hidden="true"></span>
      <span class="pname" class:unknown={!p.name} title={p.name}>{p.name || sideName(p.color)}</span>
      {#if p.points}
        <span
          class="points tabular"
          class:win={p.points === "1"}
          class:loss={p.points === "0"}
          class:draw={p.points === "½"}
          title={p.points === "1" ? t("notation.result.win") : p.points === "0" ? t("notation.result.loss") : t("notation.result.draw")}>{p.points}</span
        >
      {/if}
      {#if p.elo}<span class="pelo tabular" title="Elo">{p.elo}</span>{/if}
    {/if}
  </div>
{/snippet}

<section class="board-panel" aria-label={t("notation.board.label")}>
  <div class="fit" style:--player-h="{PLAYER_H}px" style:--gauge-w="{GAUGE_W}px">
    <div class="stage">
      {@render playerBar(top, "top")}
      <div class="gauge-slot">
        {#if gauge}
          <EvalGauge score={evaluation} orientation={session.orientation} label={evaluationLabel} />
        {/if}
      </div>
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
          {hints}
          {appraisal}
          onshapes={session.game ? (s) => session.setShapes(session.current, s.arrows, s.circles) : undefined}
          rightClickUndo={settings.rightClickUndo}
          assist={settings.heumas ? heumas : undefined}
          assistColors={settings.heumasAssist}
          circles={shapes.circles}
          moves={session.game && position?.fen === fen ? position.moves : null}
          onmove={(m) => session.play(m)}
          onundo={session.undo}
          label={boardLabel}
        />

        {#if session.choice}
          {@const c = session.choice}
          <div class="choice" role="listbox" aria-label={t("notation.variations")}>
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
                onpointerenter={() => ((hovered = i), session.moveChoice(i - c.index))}
                onpointerleave={() => hovered === i && (hovered = null)}
              >
                <span class="san"><Signs parts={moveLabel(n)} /></span>
                {#if i === 0}<span class="tag">{t("notation.tag.mainLine")}</span>{/if}
              </div>
            {/each}
          </div>
        {/if}
      </div>
      {@render playerBar(bottom, "bottom")}
    </div>
  </div>

  <div class="controls" role="toolbar" aria-label={t("notation.nav.controls")}>
    <button class="nav" onclick={session.start} disabled={session.atStart} aria-label={t("notation.nav.start")} title={t("notation.nav.startTitle")}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 3v10M12.5 3.5 6.5 8l6 4.5z" /></svg>
    </button>
    <button class="nav" onclick={session.back} disabled={session.atStart} aria-label={t("notation.nav.previous")} title={t("notation.nav.previousTitle")}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10.5 3.5 4.5 8l6 4.5z" /></svg>
    </button>
    <span class="ply tabular" aria-live="polite">
      <Signs parts={ply} />{#if position?.end && position.fen === fen}<span class="end">{" · "}{endText(position.end)}</span>{/if}
    </span>
    <button class="nav" onclick={session.forward} disabled={session.atEnd} aria-label={t("notation.nav.next")} title={t("notation.nav.nextTitle")}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 3.5 11.5 8l-6 4.5z" /></svg>
    </button>
    <button class="nav" onclick={session.end} disabled={session.atEnd} aria-label={t("notation.nav.end")} title={t("notation.nav.endTitle")}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M12.5 3v10M3.5 3.5 9.5 8l-6 4.5z" /></svg>
    </button>
    <!-- Bascule rapide : clic droit = dessiner (cercle, flèche) ou reprendre le coup. -->
    <button
      class="nav draw"
      class:on={!settings.rightClickUndo}
      onclick={() => (settings.rightClickUndo = !settings.rightClickUndo)}
      aria-pressed={!settings.rightClickUndo}
      aria-label={t("notation.draw.label")}
      title={settings.rightClickUndo ? t("notation.draw.onTitle") : t("notation.draw.offTitle")}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10.5 3 13 5.5 6 12.5 3 13l.5-3zM9 4.5 11.5 7" /></svg>
    </button>
  </div>
  {#if below}{@render below()}{/if}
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
  /* Joueur du haut, puis échiquier et jauge, puis joueur du bas ; la jauge ne
     couvre que la hauteur de l'échiquier. */
  .stage {
    display: grid;
    grid-template-columns: auto var(--gauge-w);
    grid-template-rows: var(--player-h) auto var(--player-h);
  }
  .board-wrap {
    position: relative;
    grid-column: 1;
    grid-row: 2;
    width: min(calc(100cqw - var(--gauge-w)), calc(100cqh - 2 * var(--player-h)));
  }
  .gauge-slot {
    grid-column: 2;
    grid-row: 2;
    padding: 0 8px 0 14px;
  }

  .player {
    grid-column: 1;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    padding: 0 var(--space-1);
    font-size: var(--text-md);
    white-space: nowrap;
  }
  .player.top {
    grid-row: 1;
    align-self: end;
    padding-bottom: 3px;
  }
  .player.bottom {
    grid-row: 3;
    align-self: start;
    padding-top: 3px;
  }
  .side {
    flex: none;
    width: 10px;
    height: 10px;
    border: 1px solid var(--border-strong);
    border-radius: 50%;
  }
  .side.white {
    background: #f2f1ec;
  }
  .side.black {
    background: #2b2a28;
  }
  .pname {
    overflow: hidden;
    color: var(--text-primary);
    font-weight: var(--weight-semibold);
    text-overflow: ellipsis;
  }
  .pname.unknown {
    color: var(--text-muted);
    font-weight: var(--weight-medium);
  }
  .pelo {
    flex: none;
    color: var(--text-secondary);
    font-size: var(--text-sm);
  }
  /* Résultat en pastille, comme lichess : 1 vert, 0 rouge, ½ gris. */
  .points {
    flex: none;
    min-width: 20px;
    padding: 0 5px;
    border-radius: var(--radius-sm);
    color: #fff;
    font-size: var(--text-sm);
    font-weight: var(--weight-bold);
    line-height: 20px;
    text-align: center;
  }
  .points.win {
    background: var(--success);
  }
  .points.loss {
    background: var(--danger);
  }
  .points.draw {
    background: var(--text-muted);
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
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-0-5);
    height: var(--control-h);
    flex: none;
  }
  /* À droite de la barre, sans décentrer les boutons de navigation. */
  .nav.draw {
    position: absolute;
    right: var(--space-1);
  }
  .nav.draw svg {
    fill: none;
  }
  .nav.draw.on {
    background: var(--accent-subtle);
    color: var(--accent);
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
