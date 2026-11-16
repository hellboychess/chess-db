<script lang="ts" module>
  export type Brush = "green" | "red" | "blue" | "yellow";
  export type Arrow = { from: string; to: string; brush?: Brush };
  export type Circle = { square: string; brush?: Brush };
</script>

<script lang="ts">
  // Échiquier SVG en lecture : position (FEN), dernier coup, échec, flèches et cercles.
  // Clic droit sur une case : cercle ; clic droit glissé : flèche
  // (Maj = rouge, Alt = bleu, Maj+Alt = jaune). Clic gauche : efface les annotations.
  import {
    FILES,
    kingSquare,
    parsePlacement,
    parseSquare,
    parseUci,
    trackPieces,
    turnOf,
    type Color,
    type Square,
    type TrackedPiece,
  } from "$lib/chess/board";
  import { pieceSets, type PieceSetId } from "$lib/chess/pieces";
  import { untrack } from "svelte";

  type Props = {
    fen: string;
    orientation?: Color;
    /** Dernier coup joué, en UCI (`e2e4`). */
    lastMove?: string | null;
    /** Le camp au trait est en échec : sa case de roi est signalée. */
    check?: boolean;
    /** Annotations imposées (par exemple lues dans un commentaire PGN). */
    arrows?: Arrow[];
    circles?: Circle[];
    /** Autorise le dessin au clic droit. Les dessins sont effacés à chaque changement de position. */
    drawable?: boolean;
    coordinates?: boolean;
    pieceSet?: PieceSetId;
    animate?: boolean;
    label?: string;
  };

  let {
    fen,
    orientation = "white",
    lastMove = null,
    check = false,
    arrows = [],
    circles = [],
    drawable = true,
    coordinates = true,
    pieceSet = "alpha",
    animate = true,
    label = "Échiquier",
  }: Props = $props();

  const uid = $props.id();
  const set = $derived(pieceSets[pieceSet]);
  const flipped = $derived(orientation === "black");

  // --- Position et suivi des pièces (pour les faire glisser d'une case à l'autre) ---
  let pieces = $state<TrackedPiece[]>([]);
  let placementError = $state("");
  const placement = $derived.by(() => {
    try {
      return parsePlacement(fen);
    } catch {
      return null;
    }
  });
  $effect.pre(() => {
    if (placement) {
      // Lecture hors suivi : l'effet ne dépend que de la position, pas de sa propre sortie.
      const prev = untrack(() => pieces);
      pieces = trackPieces(prev, placement);
      placementError = "";
    } else {
      placementError = "Position illisible";
    }
  });

  const highlight = $derived(lastMove ? parseUci(lastMove) : null);
  const checkSquare = $derived(check && placement ? kingSquare(placement, turnOf(fen)) : null);

  // --- Géométrie : une case = 1 unité, a8 en haut à gauche côté Blancs ---
  const col = (sq: Square) => (flipped ? 7 - (sq % 8) : sq % 8);
  const row = (sq: Square) => (flipped ? Math.floor(sq / 8) : 7 - Math.floor(sq / 8));
  const isLight = (sq: Square) => (Math.floor(sq / 8) + (sq % 8)) % 2 === 1;
  const darkSquares = Array.from({ length: 64 }, (_, sq) => sq).filter((sq) => !isLight(sq));

  // Coordonnées : chiffres dans la colonne de gauche, lettres sur la rangée du bas.
  const rankLabels = $derived(
    Array.from({ length: 8 }, (_, r) => {
      const sq = r * 8 + (flipped ? 7 : 0);
      return { text: String(r + 1), sq, light: isLight(sq) };
    }),
  );
  const fileLabels = $derived(
    Array.from({ length: 8 }, (_, f) => {
      const sq = (flipped ? 7 : 0) * 8 + f;
      return { text: FILES[f], sq, light: isLight(sq) };
    }),
  );

  // --- Annotations ---
  type Shape = { kind: "arrow"; from: Square; to: Square; brush: Brush } | { kind: "circle"; at: Square; brush: Brush };

  let drawn = $state<Shape[]>([]);
  let dragFrom = $state<{ sq: Square; brush: Brush } | null>(null);
  let dragTo = $state<Square | null>(null);

  // Nouvelle position : les dessins de l'utilisateur ne la concernent plus.
  $effect(() => {
    void fen;
    drawn = [];
  });

  const fixedShapes = $derived<Shape[]>([
    ...circles.flatMap((c): Shape[] => {
      const at = parseSquare(c.square);
      return at === null ? [] : [{ kind: "circle", at, brush: c.brush ?? "green" }];
    }),
    ...arrows.flatMap((a): Shape[] => {
      const from = parseSquare(a.from);
      const to = parseSquare(a.to);
      return from === null || to === null || from === to ? [] : [{ kind: "arrow", from, to, brush: a.brush ?? "green" }];
    }),
  ]);

  const preview = $derived<Shape | null>(
    dragFrom && dragTo !== null
      ? dragTo === dragFrom.sq
        ? { kind: "circle", at: dragTo, brush: dragFrom.brush }
        : { kind: "arrow", from: dragFrom.sq, to: dragTo, brush: dragFrom.brush }
      : null,
  );

  const brushOf = (e: PointerEvent): Brush =>
    e.shiftKey && e.altKey ? "yellow" : e.shiftKey ? "red" : e.altKey ? "blue" : "green";

  let svg: SVGSVGElement;
  function squareAt(e: PointerEvent): Square | null {
    const r = svg.getBoundingClientRect();
    const c = Math.floor(((e.clientX - r.left) / r.width) * 8);
    const rw = Math.floor(((e.clientY - r.top) / r.height) * 8);
    if (c < 0 || c > 7 || rw < 0 || rw > 7) return null;
    return flipped ? rw * 8 + (7 - c) : (7 - rw) * 8 + c;
  }

  function onPointerDown(e: PointerEvent) {
    if (e.button === 0) {
      drawn = [];
      return;
    }
    if (e.button !== 2 || !drawable) return;
    const sq = squareAt(e);
    if (sq === null) return;
    svg.setPointerCapture(e.pointerId);
    dragFrom = { sq, brush: brushOf(e) };
    dragTo = sq;
  }

  function onPointerMove(e: PointerEvent) {
    if (!dragFrom) return;
    const sq = squareAt(e);
    if (sq !== null) dragTo = sq;
  }

  function onPointerUp() {
    const shape = preview;
    dragFrom = null;
    dragTo = null;
    if (!shape) return;
    // Même tracé, même couleur : on l'efface ; autre couleur : on la remplace.
    const same = (s: Shape) =>
      s.kind === shape.kind &&
      (s.kind === "circle"
        ? s.at === (shape as typeof s).at
        : s.from === (shape as typeof s).from && s.to === (shape as typeof s).to);
    const existing = drawn.find(same);
    drawn = drawn.filter((s) => !same(s));
    if (!existing || existing.brush !== shape.brush) drawn = [...drawn, shape];
  }

  // Flèche : trait de centre à centre, arrêté à la base de la pointe (pas de recouvrement
  // des transparences), pointe triangulaire.
  const STROKE = 0.15;
  const HEAD_LEN = 0.42;
  const HEAD_HALF = 0.26;
  function arrowGeometry(from: Square, to: Square) {
    const x1 = col(from) + 0.5;
    const y1 = row(from) + 0.5;
    const x2 = col(to) + 0.5;
    const y2 = row(to) + 0.5;
    const len = Math.hypot(x2 - x1, y2 - y1);
    const ux = (x2 - x1) / len;
    const uy = (y2 - y1) / len;
    // Pointe légèrement en retrait du centre de la case d'arrivée.
    const tipX = x2 - ux * 0.12;
    const tipY = y2 - uy * 0.12;
    const baseX = tipX - ux * HEAD_LEN;
    const baseY = tipY - uy * HEAD_LEN;
    // Départ décalé du centre pour laisser la pièce lisible.
    const startX = x1 + ux * 0.22;
    const startY = y1 + uy * 0.22;
    const head = [
      [tipX, tipY],
      [baseX - uy * HEAD_HALF, baseY + ux * HEAD_HALF],
      [baseX + uy * HEAD_HALF, baseY - ux * HEAD_HALF],
    ]
      .map((p) => p.map((v) => v.toFixed(3)).join(","))
      .join(" ");
    return { startX, startY, baseX, baseY, head };
  }
</script>

<svg
  bind:this={svg}
  class="board"
  class:animate
  viewBox="0 0 8 8"
  role="img"
  aria-label={placementError ? `${label} : ${placementError}` : label}
  onpointerdown={onPointerDown}
  onpointermove={onPointerMove}
  onpointerup={onPointerUp}
  onpointercancel={() => ((dragFrom = null), (dragTo = null))}
  oncontextmenu={(e) => e.preventDefault()}
>
  <defs>
    <radialGradient id="{uid}-check">
      <stop offset="0%" style:stop-color="var(--square-check)" stop-opacity="1" />
      <stop offset="30%" style:stop-color="var(--square-check)" stop-opacity="0.85" />
      <stop offset="100%" style:stop-color="var(--square-check)" stop-opacity="0" />
    </radialGradient>
    {#if set.gradient}
      <linearGradient
        id="{uid}-pieces"
        gradientUnits="userSpaceOnUse"
        x1={set.gradient.x1}
        y1={set.gradient.y1}
        x2={set.gradient.x2}
        y2={set.gradient.y2}
      >
        <stop offset="0" stop-color="#fff" />
        <stop offset="1" stop-color="#fff" stop-opacity="0" />
      </linearGradient>
    {/if}
  </defs>

  <!-- Cases -->
  <rect width="8" height="8" style:fill="var(--square-light)" />
  {#each darkSquares as sq (sq)}
    <rect x={col(sq)} y={row(sq)} width="1" height="1" style:fill="var(--square-dark)" />
  {/each}

  {#if highlight}
    {#each highlight as sq (sq)}
      <rect x={col(sq)} y={row(sq)} width="1" height="1" style:fill="var(--square-last-move)" />
    {/each}
  {/if}
  {#if checkSquare !== null}
    <rect x={col(checkSquare)} y={row(checkSquare)} width="1" height="1" fill="url(#{uid}-check)" />
  {/if}

  {#if coordinates}
    <g class="coords" aria-hidden="true">
      {#each rankLabels as l (l.text)}
        <text
          x={col(l.sq) + 0.05}
          y={row(l.sq) + 0.05}
          dominant-baseline="hanging"
          style:fill={l.light ? "var(--coord-on-light)" : "var(--coord-on-dark)"}>{l.text}</text
        >
      {/each}
      {#each fileLabels as l (l.text)}
        <text
          x={col(l.sq) + 0.95}
          y={row(l.sq) + 0.95}
          text-anchor="end"
          style:fill={l.light ? "var(--coord-on-light)" : "var(--coord-on-dark)"}>{l.text}</text
        >
      {/each}
    </g>
  {/if}

  <!-- Pièces -->
  <g aria-hidden="true">
    {#each pieces as p (p.id)}
      <g class="piece" style:transform="translate({col(p.square)}px, {row(p.square)}px)">
        <svg width="1" height="1" viewBox="0 0 {set.viewBox} {set.viewBox}" fill-rule={set.fillRule}>
          {#each set.pieces[p.code] as path, i (i)}
            <path
              fill={path.fill === "gradient" ? `url(#${uid}-pieces)` : path.fill}
              stroke={path.stroke}
              stroke-width={path.strokeWidth}
              d={path.d}
            />
          {/each}
        </svg>
      </g>
    {/each}
  </g>

  <!-- Annotations -->
  <g class="shapes" aria-hidden="true">
    {#each [...fixedShapes, ...drawn, ...(preview ? [preview] : [])] as s, i (i)}
      <g style:fill="var(--arrow-{s.brush})" style:stroke="var(--arrow-{s.brush})" class:preview={s === preview}>
        {#if s.kind === "circle"}
          <circle cx={col(s.at) + 0.5} cy={row(s.at) + 0.5} r="0.45" fill="none" stroke-width="0.07" />
        {:else}
          {@const a = arrowGeometry(s.from, s.to)}
          <line x1={a.startX} y1={a.startY} x2={a.baseX} y2={a.baseY} stroke-width={STROKE} />
          <polygon points={a.head} stroke="none" />
        {/if}
      </g>
    {/each}
  </g>
</svg>

<style>
  .board {
    display: block;
    width: 100%;
    height: auto;
    aspect-ratio: 1;
    user-select: none;
    touch-action: none;
    border-radius: var(--radius-xs);
    box-shadow: var(--shadow-md);
  }
  .coords {
    font-family: var(--font-sans);
    font-size: 0.19px;
    font-weight: var(--weight-semibold);
    pointer-events: none;
  }
  .animate .piece {
    transition: transform var(--duration-piece) var(--ease);
  }
  .shapes {
    pointer-events: none;
  }
  .preview {
    opacity: 0.6;
  }
</style>
