<script lang="ts" module>
  import type { LegalMove } from "$lib/chess/types";

  export type Brush = "green" | "red" | "blue" | "yellow";
  export type Arrow = { from: string; to: string; brush?: Brush };
  export type Circle = { square: string; brush?: Brush };
  /** Mode saisie de position : ce que l'utilisateur fait sur l'échiquier. */
  export type EditAction =
    | { kind: "click"; square: string; button: 0 | 2 }
    | { kind: "move"; from: string; to: string }
    | { kind: "remove"; from: string };
  export type { LegalMove };
</script>

<script lang="ts">
  // Échiquier SVG.
  // Jeu (`moves` fourni) : clic sur une pièce puis sur sa case d'arrivée, ou
  // glisser-déposer ; les arrivées possibles sont marquées ; une promotion
  // propose le choix de la pièce, sauf si la promotion automatique en dame est réglée (Paramètres).
  // Une pièce qui n'a qu'une seule case d'arrivée joue
  // son coup dès qu'on clique dessus.
  // Par la case d'arrivée : un clic sur une case où une seule pièce peut aller joue
  // le coup aussitôt ; si plusieurs le peuvent, elles sont entourées et l'on glisse
  // de la case d'arrivée vers celle qui doit s'y rendre (ou on la clique ensuite).
  // Saisie assistée (`assist`, Heumas) : un clic sur une pièce qui a plusieurs
  // arrivées joue son meilleur coup, un clic sur une case où plusieurs pièces
  // peuvent aller joue le meilleur coup vers cette case. Reprendre ce coup puis
  // recliquer au même endroit propose le suivant du classement, puis revient au
  // premier. Glisser reste une saisie manuelle.
  // Analyse assistée (`assistColors`) : en tenant une pièce un instant, ses cases
  // d'arrivée se colorent du vert (meilleur coup) au rouge (mauvais) ; relâcher
  // alors sans bouger ne joue rien, on glisse vers la case choisie.
  // Clic droit : reprend le dernier coup (`onundo`), ou dessine un cercle quand
  // `rightClickUndo` est coupé (comme lichess). Clic droit glissé : flèche ;
  // Ctrl+clic droit : cercle (Maj = rouge, Alt = bleu, Maj+Alt = jaune).
  // Clic gauche : efface les annotations dessinées.
  // Saisie de position (`edit`) : les clics et déplacements sont transmis à `onedit`.
  import {
    FILES,
    kingSquare,
    parsePlacement,
    parseSquare,
    parseUci,
    squareName,
    trackPieces,
    turnOf,
    type Color,
    type Square,
    type TrackedPiece,
  } from "$lib/chess/board";
  import { pieceSets, type PieceCode, type PieceSetId } from "$lib/chess/pieces";
  import { settings } from "$lib/settings.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import type { BoardGlyph } from "$lib/chess/glyphs";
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
    /** Appréciation du coup (badge coloré en haut à droite de la case d'arrivée), au-dessus des flèches. */
    appraisal?: BoardGlyph | null;
    /** Flèches ajoutées, que le dessin ne touche pas (meilleur coup du moteur…). */
    hints?: Arrow[];
    /**
     * Autorise le dessin au clic droit. Sans `onshapes`, les dessins sont effacés à chaque
     * changement de position ; avec, ils modifient `arrows` / `circles` (gardés par le parent).
     */
    drawable?: boolean;
    /** Dessin au clic droit : nouvelles flèches et nouveaux cercles de la position. */
    onshapes?: (shapes: { arrows: Arrow[]; circles: Circle[] }) => void;
    coordinates?: boolean;
    pieceSet?: PieceSetId;
    animate?: boolean;
    label?: string;
    /** Coups légaux de la position : l'échiquier devient jouable. */
    moves?: LegalMove[] | null;
    onmove?: (move: LegalMove) => void;
    /** Clic droit simple : reprendre le dernier coup. */
    onundo?: () => void;
    /** Le clic droit simple reprend le coup (`onundo`) ; sinon il dessine un cercle. */
    rightClickUndo?: boolean;
    /**
     * Saisie assistée (Heumas) : classe des coups candidats (UCI) de `fen`, du
     * meilleur au moins bon. Absente : saisie classique (choix de la pièce ou de la case).
     */
    assist?: (fen: string, moves: string[]) => Promise<{ uci: string; score: number }[]>;
    /** Analyse assistée : appui long sur une pièce = arrivées colorées selon Heumas. */
    assistColors?: boolean;
    /** Mode saisie de position. */
    edit?: boolean;
    onedit?: (action: EditAction) => void;
  };

  let {
    fen,
    orientation = "white",
    lastMove = null,
    check = false,
    arrows = [],
    circles = [],
    appraisal = null,
    hints = [],
    drawable = true,
    onshapes,
    coordinates = true,
    pieceSet = "alpha",
    animate = true,
    label,
    moves = null,
    onmove,
    onundo,
    rightClickUndo = true,
    assist,
    assistColors = false,
    edit = false,
    onedit,
  }: Props = $props();

  const uid = $props.id();
  const set = $derived(pieceSets[pieceSet]);
  const flipped = $derived(orientation === "black");
  const boardLabel = $derived(label ?? t("notation.board.label"));

  // --- Position et suivi des pièces (pour les faire glisser d'une case à l'autre) ---
  let pieces = $state<TrackedPiece[]>([]);
  let unreadable = $state(false);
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
      unreadable = false;
    } else {
      unreadable = true;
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

  let svg: SVGSVGElement;
  /** Position du pointeur en unités de l'échiquier (0 à 8), sans bornage. */
  function boardPoint(e: PointerEvent) {
    const r = svg.getBoundingClientRect();
    return { x: ((e.clientX - r.left) / r.width) * 8, y: ((e.clientY - r.top) / r.height) * 8 };
  }
  function squareAt(e: PointerEvent): Square | null {
    const { x, y } = boardPoint(e);
    const c = Math.floor(x);
    const rw = Math.floor(y);
    if (c < 0 || c > 7 || rw < 0 || rw > 7) return null;
    return flipped ? rw * 8 + (7 - c) : (7 - rw) * 8 + c;
  }

  // --- Jeu ---
  const playable = $derived(!!moves && !edit);
  /** Coups légaux par case de départ. */
  const byFrom = $derived.by(() => {
    const m = new Map<Square, LegalMove[]>();
    for (const mv of moves ?? []) {
      const from = parseSquare(mv.from);
      if (from === null) continue;
      m.set(from, [...(m.get(from) ?? []), mv]);
    }
    return m;
  });

  /** Pièces (cases de départ distinctes) qui peuvent aller sur chaque case. */
  const byTo = $derived.by(() => {
    const m = new Map<Square, Square[]>();
    for (const mv of moves ?? []) {
      const from = parseSquare(mv.from);
      const to = parseSquare(mv.to);
      if (from === null || to === null) continue;
      const list = m.get(to) ?? [];
      if (!list.includes(from)) list.push(from);
      m.set(to, list);
    }
    return m;
  });

  let selected = $state<Square | null>(null);
  /**
   * Case d'arrivée choisie d'abord, quand plusieurs pièces peuvent s'y rendre :
   * `held` tant que le bouton reste enfoncé (glisser vers la pièce), `hover` = case survolée.
   */
  let destination = $state<{ to: Square; sources: Square[]; held: boolean; hover: Square | null } | null>(null);
  let drag = $state<{ from: Square; code: PieceCode; x: number; y: number; moved: boolean; wasSelected: boolean } | null>(null);
  let promotion = $state<{ to: Square; options: LegalMove[] } | null>(null);
  /** Coup posé à la main : pas de glissement de la pièce depuis sa case de départ. */
  let dropped = $state(false);

  // Nouvelle position : sélection, promotion et dessins ne la concernent plus.
  $effect(() => {
    void fen;
    untrack(() => {
      selected = null;
      destination = null;
      promotion = null;
      drawn = [];
      // Le cycle Heumas ne survit qu'à l'aller-retour « coup proposé / reprise ».
      if (cycle && !samePosition(fen, cycle.fen) && !samePosition(fen, cycle.after)) cycle = null;
      stopShading();
      rankings.clear();
    });
    requestAnimationFrame(() => (dropped = false));
  });

  const targets = $derived.by(() => {
    const from = drag?.from ?? selected;
    if (from === null || !playable) return [];
    const seen = new Set<Square>();
    for (const mv of byFrom.get(from) ?? []) {
      const to = parseSquare(mv.to);
      if (to !== null) seen.add(to);
    }
    return [...seen];
  });

  // --- Saisie assistée (Heumas) ---

  /** Dernière proposition : position, case cliquée, classement, rang joué, position atteinte. */
  let cycle: { fen: string; trigger: Square; ranked: LegalMove[]; index: number; after: string } | null = null;
  /** Numéro de la dernière demande de classement (une réponse périmée est ignorée). */
  let assistRequest = 0;

  type Ranked = { uci: string; score: number }[];
  /** Classements de la position affichée, par pièce (`f` + case) ou par case d'arrivée (`t` + case). */
  const rankings = new Map<string, Promise<Ranked>>();
  /** Coups soumis à Heumas : les sous-promotions se font en glissant la pièce. */
  const heumasOptions = (list: LegalMove[]) => list.filter((m) => !m.promotion || m.promotion === "q");

  function ranking(key: string, options: LegalMove[]): Promise<Ranked> {
    let p = rankings.get(key);
    if (!p) {
      // Classement impossible : l'ordre des coups légaux sert.
      p = assist!(fen, options.map((m) => m.uci)).catch((): Ranked => []);
      rankings.set(key, p);
    }
    return p;
  }

  // --- Analyse assistée : couleurs des arrivées de la pièce tenue ---
  type Shade = "best" | "good" | "dubious" | "bad";
  /** Appui au-delà duquel les couleurs paraissent (et relâcher sans bouger ne joue plus). */
  const LONG_PRESS_MS = 300;
  let shading = $state<{ from: Square; colors: Map<Square, Shade> } | null>(null);
  let holdTimer: ReturnType<typeof setTimeout> | undefined;

  /** Écart au meilleur coup (centipions) : couleur de la case. */
  function shade(loss: number): Shade {
    return loss <= 20 ? "best" : loss <= 80 ? "good" : loss <= 250 ? "dubious" : "bad";
  }

  function startShading(from: Square) {
    stopShading();
    const options = heumasOptions(byFrom.get(from) ?? []);
    if (!assist || !assistColors || options.length < 2) return;
    const at = fen;
    const ranked = ranking(`f${from}`, options);
    holdTimer = setTimeout(async () => {
      const r = await ranked;
      if (fen !== at || drag?.from !== from || r.length === 0) return;
      const best = Math.max(...r.map((x) => x.score));
      const bySquare = new Map<Square, number>();
      for (const { uci, score } of r) {
        const to = parseSquare(uci.slice(2, 4));
        if (to !== null && score > (bySquare.get(to) ?? -Infinity)) bySquare.set(to, score);
      }
      const colors = new Map<Square, Shade>();
      for (const [sq, score] of bySquare) colors.set(sq, shade(best - score));
      shading = { from, colors };
    }, LONG_PRESS_MS);
  }

  /** Efface les couleurs ; vrai si elles étaient affichées (la pièce a été regardée). */
  function stopShading(): boolean {
    clearTimeout(holdTimer);
    const shown = shading !== null;
    shading = null;
    return shown;
  }

  /** Même position (placement, trait, roques, prise en passant), compteurs ignorés. */
  function samePosition(a: string, b: string) {
    return a.split(" ").slice(0, 4).join(" ") === b.split(" ").slice(0, 4).join(" ");
  }

  /**
   * Joue le meilleur des `candidates` (clic sur `trigger`), ou le suivant du
   * classement si l'on revient de la proposition précédente au même endroit.
   * Sous-promotions écartées : elles restent possibles en glissant la pièce.
   */
  async function assisted(trigger: Square, candidates: LegalMove[], key: string) {
    selected = null;
    destination = null;
    const at = fen;
    if (!(cycle && cycle.trigger === trigger && samePosition(cycle.fen, at))) {
      const options = heumasOptions(candidates);
      const request = ++assistRequest;
      const order = await ranking(key, options);
      if (request !== assistRequest || fen !== at) return; // position changée entre-temps
      const ranked = order.map((r) => options.find((m) => m.uci === r.uci)).filter((m): m is LegalMove => !!m);
      for (const m of options) if (!ranked.includes(m)) ranked.push(m);
      if (ranked.length === 0) return;
      cycle = { fen: at, trigger, ranked, index: 0, after: "" };
    } else {
      cycle.index = (cycle.index + 1) % cycle.ranked.length;
    }
    const mv = cycle.ranked[cycle.index];
    cycle.after = mv.fen;
    dropped = false;
    onmove?.(mv);
  }

  function play(from: Square, to: Square) {
    const options = (byFrom.get(from) ?? []).filter((m) => m.to === squareName(to));
    selected = null;
    if (options.length === 0) return false;
    if (options.length > 1) {
      // Promotion automatique en dame : jouer directement le coup de dame.
      const queen = options.find((m) => m.promotion === "q");
      if (settings.autoQueen && queen) {
        onmove?.(queen);
        return true;
      }
      // Promotion : la dame d'abord, comme dans le menu affiché.
      const order = "qrbn";
      promotion = { to, options: [...options].sort((a, b) => order.indexOf(a.promotion!) - order.indexOf(b.promotion!)) };
      return true;
    }
    onmove?.(options[0]);
    return true;
  }

  // --- Annotations ---
  type Shape = { kind: "arrow"; from: Square; to: Square; brush: Brush } | { kind: "circle"; at: Square; brush: Brush };

  let drawn = $state<Shape[]>([]);
  let dragFrom = $state<{ sq: Square; brush: Brush; ctrl: boolean } | null>(null);
  let dragTo = $state<Square | null>(null);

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

  const hintShapes = $derived<Shape[]>(
    hints.flatMap((a): Shape[] => {
      const from = parseSquare(a.from);
      const to = parseSquare(a.to);
      return from === null || to === null || from === to ? [] : [{ kind: "arrow", from, to, brush: a.brush ?? "blue" }];
    }),
  );

  // Saisie par la case d'arrivée : flèche de la pièce survolée vers la case choisie.
  const destinationArrow = $derived<Shape | null>(
    destination?.hover != null && destination.sources.includes(destination.hover)
      ? { kind: "arrow", from: destination.hover, to: destination.to, brush: "green" }
      : null,
  );

  // Aperçu : la flèche dès que le pointeur quitte la case ; le cercle seulement avec Ctrl.
  const preview = $derived<Shape | null>(
    dragFrom && dragTo !== null
      ? dragTo === dragFrom.sq
        ? dragFrom.ctrl
          ? { kind: "circle", at: dragTo, brush: dragFrom.brush }
          : null
        : { kind: "arrow", from: dragFrom.sq, to: dragTo, brush: dragFrom.brush }
      : null,
  );

  const brushOf = (e: PointerEvent): Brush =>
    e.shiftKey && e.altKey ? "yellow" : e.shiftKey ? "red" : e.altKey ? "blue" : "green";

  function toggleShape(shape: Shape) {
    // Même tracé, même couleur : on l'efface ; autre couleur : on la remplace.
    const same = (s: Shape) =>
      s.kind === shape.kind &&
      (s.kind === "circle"
        ? s.at === (shape as typeof s).at
        : s.from === (shape as typeof s).from && s.to === (shape as typeof s).to);
    const toggled = (list: Shape[]) => {
      const existing = list.find(same);
      const rest = list.filter((s) => !same(s));
      return !existing || existing.brush !== shape.brush ? [...rest, shape] : rest;
    };
    if (onshapes) {
      // Dessins gardés par le parent (dans le coup) : il reçoit la nouvelle liste.
      const next = toggled(fixedShapes);
      onshapes({
        arrows: next.flatMap((s) => (s.kind === "arrow" ? [{ from: squareName(s.from), to: squareName(s.to), brush: s.brush }] : [])),
        circles: next.flatMap((s) => (s.kind === "circle" ? [{ square: squareName(s.at), brush: s.brush }] : [])),
      });
      return;
    }
    drawn = toggled(drawn);
  }

  // --- Pointeur ---
  function onPointerDown(e: PointerEvent) {
    if (promotion) {
      promotion = null; // clic hors du choix : annulé
      return;
    }
    if (e.button === 2) {
      const sq = squareAt(e);
      if (sq === null) return;
      svg.setPointerCapture(e.pointerId);
      dragFrom = { sq, brush: brushOf(e), ctrl: e.ctrlKey || e.metaKey };
      dragTo = sq;
      return;
    }
    if (e.button !== 0) return;
    drawn = [];
    const sq = squareAt(e);
    if (sq === null) return;
    const code = placement?.get(sq);

    if (edit) {
      if (code) {
        svg.setPointerCapture(e.pointerId);
        drag = { from: sq, code, ...boardPoint(e), moved: false, wasSelected: false };
      } else onedit?.({ kind: "click", square: squareName(sq), button: 0 });
      return;
    }
    if (!playable) return;
    // Case d'arrivée déjà choisie : clic sur l'une des pièces qui peuvent s'y rendre.
    if (destination && destination.sources.includes(sq)) {
      const to = destination.to;
      destination = null;
      dropped = false;
      play(sq, to);
      return;
    }
    destination = null;
    // Deuxième clic : sur une case d'arrivée de la pièce choisie.
    if (selected !== null && selected !== sq && targets.includes(sq)) {
      dropped = false;
      play(selected, sq);
      return;
    }
    if (code && byFrom.has(sq)) {
      e.preventDefault();
      svg.setPointerCapture(e.pointerId);
      const wasSelected = selected === sq;
      selected = sq;
      drag = { from: sq, code, ...boardPoint(e), moved: false, wasSelected };
      startShading(sq);
      return;
    }
    selected = null;
    // Clic sur une case d'arrivée : une seule pièce peut y aller, le coup est joué ;
    // plusieurs, on glisse (ou on clique ensuite) vers celle qui doit s'y rendre.
    const sources = byTo.get(sq) ?? [];
    if (sources.length === 1) {
      dropped = false;
      play(sources[0], sq);
    } else if (sources.length > 1 && assist) {
      e.preventDefault();
      void assisted(sq, (moves ?? []).filter((m) => m.to === squareName(sq)), `t${sq}`);
    } else if (sources.length > 1) {
      e.preventDefault();
      svg.setPointerCapture(e.pointerId);
      destination = { to: sq, sources, held: true, hover: sq };
    }
  }

  function onPointerMove(e: PointerEvent) {
    if (destination?.held) {
      destination = { ...destination, hover: squareAt(e) };
      return;
    }
    if (dragFrom) {
      const sq = squareAt(e);
      if (sq !== null) dragTo = sq;
      return;
    }
    if (!drag) return;
    const p = boardPoint(e);
    const moved = drag.moved || Math.hypot(p.x - (col(drag.from) + 0.5), p.y - (row(drag.from) + 0.5)) > 0.35;
    drag = { ...drag, ...p, moved };
  }

  function onPointerUp(e: PointerEvent) {
    if (destination?.held) {
      const d = destination;
      const at = squareAt(e);
      if (at !== null && at !== d.to && d.sources.includes(at)) {
        destination = null;
        dropped = false;
        play(at, d.to);
      } else if (at === d.to) {
        destination = { ...d, held: false, hover: null }; // simple clic : choisir la pièce ensuite
      } else {
        destination = null; // relâché ailleurs : abandon
      }
      return;
    }
    if (dragFrom) {
      const from = dragFrom;
      const to = dragTo;
      dragFrom = null;
      dragTo = null;
      if (to === null) return;
      if (to !== from.sq) {
        if (drawable) toggleShape({ kind: "arrow", from: from.sq, to, brush: from.brush });
      } else if (edit && !from.ctrl) {
        onedit?.({ kind: "click", square: squareName(to), button: 2 });
      } else if (from.ctrl || !rightClickUndo || !onundo) {
        if (drawable) toggleShape({ kind: "circle", at: to, brush: from.brush });
      } else {
        onundo();
      }
      return;
    }
    if (!drag) return;
    const d = drag;
    drag = null;
    const looked = stopShading();
    const target = squareAt(e);
    if (edit) {
      if (!d.moved) onedit?.({ kind: "click", square: squareName(d.from), button: 0 });
      else if (target === null) onedit?.({ kind: "remove", from: squareName(d.from) });
      else if (target !== d.from) onedit?.({ kind: "move", from: squareName(d.from), to: squareName(target) });
      return;
    }
    if (d.moved && target !== null && target !== d.from && targets.includes(target)) {
      dropped = true;
      play(d.from, target);
    } else if (!d.moved && !d.wasSelected) {
      // Simple clic sur une pièce qu'on vient de choisir : si elle n'a qu'une case
      // d'arrivée, le coup est joué tout de suite (sinon la pièce reste choisie).
      const dests = [
        ...new Set((byFrom.get(d.from) ?? []).map((mv) => parseSquare(mv.to)).filter((s): s is Square => s !== null)),
      ];
      if (dests.length === 1) {
        dropped = false;
        play(d.from, dests[0]);
      } else if (dests.length > 1 && assist) {
        // Appui long (couleurs affichées) : on a regardé, rien n'est joué.
        if (looked) selected = null;
        else void assisted(d.from, byFrom.get(d.from) ?? [], `f${d.from}`);
      }
    } else if (!d.moved && d.wasSelected) {
      selected = null; // clic sur la pièce déjà choisie : on la repose
    }
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "Escape" && (promotion || selected !== null || destination)) {
      e.preventDefault();
      e.stopPropagation();
      promotion = null;
      selected = null;
      destination = null;
    }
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

  // Badge de l'appréciation : coin haut-droit de la case d'arrivée (unités = fraction de case).
  // Le dessin suit l'orientation de l'échiquier.
  const BADGE_R = 0.2;
  const badge = $derived.by(() => {
    const sq = appraisal ? parseSquare(appraisal.square) : null;
    if (!appraisal || sq === null) return null;
    return { x: col(sq) + 0.91, y: row(sq) + 0.08, text: appraisal.text, color: appraisal.color };
  });

  /** Case de la k-ième pièce du choix de promotion : vers le centre depuis la case d'arrivée. */
  function promoSlot(to: Square, k: number) {
    const down = row(to) === 0;
    return { x: col(to), y: down ? k : 7 - k };
  }
  const promoCode = (m: LegalMove): PieceCode =>
    `${turnOf(fen) === "white" ? "w" : "b"}${m.promotion!.toUpperCase()}` as PieceCode;
</script>

<!-- Capture : Échap ferme le choix de promotion avant les raccourcis de la fenêtre. -->
<svelte:window onkeydowncapture={onKeydown} />

<!-- Une pièce dessinée dans un carré d'une unité. -->
{#snippet glyph(code: PieceCode)}
  <svg width="1" height="1" viewBox="0 0 {set.viewBox} {set.viewBox}" fill-rule={set.fillRule}>
    {#each set.pieces[code] as path, i (i)}
      <path
        fill={path.fill === "gradient" ? `url(#${uid}-pieces)` : path.fill}
        stroke={path.stroke}
        stroke-width={path.strokeWidth}
        d={path.d}
      />
    {/each}
  </svg>
{/snippet}

<svg
  bind:this={svg}
  class="board"
  class:animate={animate && !dropped}
  class:playable
  class:edit
  class:dragging={drag?.moved}
  viewBox="0 0 8 8"
  role="img"
  aria-label={unreadable ? t("notation.board.unreadable", { label: boardLabel }) : boardLabel}
  onpointerdown={onPointerDown}
  onpointermove={onPointerMove}
  onpointerup={onPointerUp}
  onpointercancel={() => ((dragFrom = null), (dragTo = null), (drag = null), (destination = null), stopShading())}
  oncontextmenu={(e) => e.preventDefault()}
>
  <defs>
    <filter id="{uid}-glyph-shadow" x="-50%" y="-50%" width="200%" height="200%">
      <feDropShadow dx="0.04" dy="0.07" stdDeviation="0.05" flood-opacity="0.5" />
    </filter>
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
  {#if selected !== null}
    <rect x={col(selected)} y={row(selected)} width="1" height="1" style:fill="var(--square-selected)" />
  {/if}
  {#if destination}
    <rect x={col(destination.to)} y={row(destination.to)} width="1" height="1" style:fill="var(--square-selected)" />
  {/if}
  {#if shading && drag?.from === shading.from}
    {#each [...shading.colors] as [sq, s] (sq)}
      <rect x={col(sq)} y={row(sq)} width="1" height="1" style:fill="var(--assist-{s})" />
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

  <!-- Pièces (la pièce tirée reste en place, estompée, pendant le glisser) -->
  <g aria-hidden="true">
    {#each pieces as p (p.id)}
      <g
        class="piece"
        class:lifted={drag?.moved && drag.from === p.square}
        style:transform="translate({col(p.square)}px, {row(p.square)}px)"
      >
        {@render glyph(p.code)}
      </g>
    {/each}
  </g>

  <!-- Arrivées possibles : point sur une case vide, anneau sur une prise -->
  <g class="targets" aria-hidden="true">
    {#each targets as sq (sq)}
      {#if placement?.has(sq)}
        <circle cx={col(sq) + 0.5} cy={row(sq) + 0.5} r="0.46" class="capture" />
      {:else}
        <circle cx={col(sq) + 0.5} cy={row(sq) + 0.5} r="0.15" class="dot" />
      {/if}
    {/each}
    <!-- Pièces qui peuvent aller sur la case d'arrivée choisie -->
    {#each destination?.sources ?? [] as sq (sq)}
      <circle cx={col(sq) + 0.5} cy={row(sq) + 0.5} r="0.46" class="capture" />
    {/each}
  </g>

  <!-- Annotations -->
  <g class="shapes" aria-hidden="true">
    {#each [...fixedShapes, ...hintShapes, ...drawn, ...(preview ? [preview] : []), ...(destinationArrow ? [destinationArrow] : [])] as s, i (i)}
      <g
        style:fill="var(--arrow-{s.brush})"
        style:stroke="var(--arrow-{s.brush})"
        class:preview={s === preview || s === destinationArrow}
      >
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

  <!-- Signes d'annotation du coup : au-dessus des pièces et des flèches -->
  {#if badge}
    <g class="glyphs" aria-hidden="true" filter="url(#{uid}-glyph-shadow)">
      <circle cx={badge.x} cy={badge.y} r={BADGE_R} fill={badge.color} />
      <text x={badge.x} y={badge.y} fill="#fff">{badge.text}</text>
    </g>
  {/if}

  <!-- Pièce en cours de glisser, au-dessus de tout -->
  {#if drag?.moved}
    <g class="held" aria-hidden="true" style:transform="translate({drag.x - 0.5}px, {drag.y - 0.5}px)">
      {@render glyph(drag.code)}
    </g>
  {/if}

  <!-- Choix de la pièce de promotion -->
  {#if promotion}
    {@const p = promotion}
    <rect class="veil" width="8" height="8" />
    {#each p.options as m, k (m.uci)}
      {@const slot = promoSlot(p.to, k)}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <g
        class="promo"
        style:transform="translate({slot.x}px, {slot.y}px)"
        onpointerdown={(e) => {
          e.stopPropagation();
          promotion = null;
          onmove?.(m);
        }}
      >
        <title>{m.san}</title>
        <circle cx="0.5" cy="0.5" r="0.48" />
        {@render glyph(promoCode(m))}
      </g>
    {/each}
  {/if}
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
  .playable,
  .edit {
    cursor: pointer;
  }
  .dragging {
    cursor: grabbing;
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
  .piece.lifted {
    opacity: 0.35;
  }
  .held {
    pointer-events: none;
    filter: drop-shadow(0 0.06px 0.08px rgb(0 0 0 / 0.5));
  }
  .targets {
    pointer-events: none;
  }
  .dot {
    fill: var(--square-move-dest);
  }
  .capture {
    fill: none;
    stroke: var(--square-move-dest);
    stroke-width: 0.08;
  }
  .shapes {
    pointer-events: none;
  }
  /* Les badges débordent de la case du bord droit : l'échiquier ne les coupe pas. */
  .board {
    overflow: visible;
  }
  .glyphs {
    pointer-events: none;
  }
  .glyphs text {
    font-family: var(--font-sans);
    font-size: 0.24px;
    font-weight: 700;
    text-anchor: middle;
    dominant-baseline: central;
  }
  .preview {
    opacity: 0.6;
  }
  .veil {
    fill: rgb(0 0 0 / 0.45);
  }
  .promo {
    cursor: pointer;
  }
  .promo circle {
    fill: var(--bg-elevated);
    stroke: var(--border-strong);
    stroke-width: 0.03;
  }
  .promo:hover circle {
    fill: var(--accent-subtle);
    stroke: var(--accent);
  }
</style>
