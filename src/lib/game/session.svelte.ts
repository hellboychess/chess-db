// Partie affichée dans la fenêtre principale : coup courant, orientation et
// déplacements dans l'arbre des coups. Partagée par l'échiquier, la notation,
// les menus, la barre d'outils et les raccourcis clavier.
//
// Un coup joué sur l'échiquier qui n'est pas dans la partie s'y ajoute en
// variante provisoire : en mémoire seulement, perdue en changeant de partie
// (l'enregistrement dans la base viendra avec l'éditeur, en phase 4).

import { endOfLine } from "$lib/chess/tree";
import { STARTING_FEN, turnOf, type Color } from "$lib/chess/board";
import type { Game, LegalMove, MoveNode } from "$lib/chess/types";

/** Menu des variantes ouvert : les suites possibles et celle mise en avant. */
export type VariationChoice = { options: number[]; index: number };

/** Partie sans en-tête, depuis une position (nouvelle partie, position saisie). */
export function blankGame(fen = STARTING_FEN, title = "Nouvelle partie"): Game {
  const fullmove = Number(fen.trim().split(/\s+/)[5]) || 1;
  return {
    header: {
      id: -1,
      white: title,
      black: "",
      whiteElo: 0,
      blackElo: 0,
      event: "",
      site: "",
      date: "",
      round: "",
      result: "*",
      eco: "",
      ecoDeduced: false,
      opening: "",
      openingDetail: "",
      plycount: 0,
      hasError: false,
      annotations: 0,
    },
    fen: fen === STARTING_FEN ? null : fen,
    startFen: fen,
    nodes: [{ parent: null, children: [], san: "", uci: "", fen, number: fullmove, white: turnOf(fen) === "black" }],
    tags: [],
  };
}

export class GameSession {
  game = $state.raw<Game | null>(null);
  /** Nœud affiché (0 = position de départ). */
  current = $state(0);
  orientation = $state<Color>("white");
  /** Menu des variantes, ouvert quand on avance sur un coup qui a des variantes. */
  choice = $state<VariationChoice | null>(null);
  /** Ouvrir le menu des variantes en avançant (Paramètres). */
  variationMenu = true;

  readonly nodes: MoveNode[] = $derived(this.game?.nodes ?? []);
  readonly node: MoveNode | null = $derived(this.nodes[this.current] ?? this.nodes[0] ?? null);
  readonly atStart = $derived(this.current === 0);
  readonly atEnd = $derived(!this.node || this.node.children.length === 0);
  /** La partie contient des coups joués à la main, non enregistrés. */
  readonly edited = $derived(this.nodes.some((n) => n.provisional));
  /** Partie hors base (nouvelle partie, position saisie). */
  readonly blank = $derived(!!this.game && this.game.header.id < 0);

  /** Affiche une nouvelle partie à sa position de départ (l'orientation est conservée). */
  load(game: Game | null) {
    this.game = game;
    this.current = 0;
    this.choice = null;
  }

  go(n: number | null | undefined) {
    if (n !== null && n !== undefined && this.nodes[n]) {
      this.current = n;
      this.choice = null;
    }
  }
  start = () => this.go(0);
  back = () => this.go(this.node?.parent);
  /** Coup suivant ; s'il y a des variantes, ouvre d'abord le menu pour choisir. */
  forward = () => {
    const children = this.node?.children ?? [];
    if (this.choice) return this.confirm();
    if (children.length > 1 && this.variationMenu) this.choice = { options: children, index: 0 };
    else this.go(children[0]);
  };
  end = () => {
    if (this.game) this.go(endOfLine(this.nodes, this.current));
  };

  /** Menu des variantes : met en avant la suite précédente ou suivante. */
  moveChoice(delta: number) {
    const c = this.choice;
    if (!c) return;
    this.choice = { ...c, index: Math.max(0, Math.min(c.options.length - 1, c.index + delta)) };
  }
  /** Menu des variantes : joue la suite mise en avant (ou celle donnée). */
  confirm(index?: number) {
    const c = this.choice;
    if (c) this.go(c.options[index ?? c.index]);
  }
  cancelChoice = () => {
    this.choice = null;
  };

  /**
   * Variante voisine (précédente ou suivante) de la ligne affichée. On remonte
   * jusqu'au dernier embranchement — le coup lui-même s'il a des alternatives,
   * sinon le début de la variante ou de la sous-variante où l'on se trouve —
   * puis on va au premier coup de la variante voisine.
   */
  sibling(delta: number) {
    let n = this.current;
    let parent = this.nodes[n]?.parent ?? null;
    while (parent !== null && this.nodes[parent].children.length === 1) {
      n = parent;
      parent = this.nodes[n].parent;
    }
    if (parent === null) return;
    const siblings = this.nodes[parent].children;
    const i = siblings.indexOf(n) + delta;
    if (i >= 0 && i < siblings.length) this.go(siblings[i]);
  }

  flip = () => {
    this.orientation = this.orientation === "white" ? "black" : "white";
  };

  /**
   * Coup joué sur l'échiquier : s'il existe déjà à partir de la position
   * affichée, on y avance ; sinon il s'ajoute en variante provisoire (ou
   * prolonge la ligne si elle s'arrêtait là).
   */
  play(move: LegalMove) {
    const game = this.game;
    if (!game || !this.node) return;
    const nodes = game.nodes.slice();
    const [id, added] = this.extend(nodes, this.current, move);
    if (added) this.game = { ...game, nodes };
    this.go(id);
  }

  /**
   * Ajoute une ligne (analyse du moteur) à partir de la position affichée, en
   * variante provisoire ; les coups déjà dans la partie sont repris tels quels. La
   * position affichée ne change pas. Renvoie le dernier nœud de la ligne.
   */
  insertLine(moves: LegalMove[]): number {
    const game = this.game;
    if (!game || !this.node) return this.current;
    const nodes = game.nodes.slice();
    let at = this.current;
    let changed = false;
    for (const move of moves) {
      const [id, added] = this.extend(nodes, at, move);
      at = id;
      changed ||= added;
    }
    if (changed) this.game = { ...game, nodes };
    return at;
  }

  /** Suite `move` du nœud `at` dans `nodes` (modifié sur place) : existante, ou ajoutée. */
  private extend(nodes: MoveNode[], at: number, move: LegalMove): [number, boolean] {
    const parent = nodes[at];
    const existing = parent.children.find((c) => nodes[c].uci === move.uci);
    if (existing !== undefined) return [existing, false];
    const parentFen = parent.fen.trim().split(/\s+/);
    const id = nodes.length;
    nodes.push({
      parent: at,
      children: [],
      san: move.san,
      uci: move.uci,
      fen: move.fen,
      number: Number(parentFen[5]) || 1,
      white: parentFen[1] !== "b",
      provisional: true,
    });
    nodes[at] = { ...parent, children: [...parent.children, id] };
    return [id, true];
  }

  /**
   * Clic droit : reprend le dernier coup. Un coup provisoire sans suite est
   * retiré de la partie ; un coup de la partie fait seulement reculer.
   */
  undo = () => {
    const game = this.game;
    const node = this.node;
    if (!game || !node || node.parent === null) return;
    if (this.choice) return this.cancelChoice();
    const parent = node.parent;
    if (node.provisional && node.children.length === 0) {
      const nodes = game.nodes.slice();
      nodes[parent] = { ...nodes[parent], children: nodes[parent].children.filter((c) => c !== this.current) };
      // Le nœud reste dans le tableau (les numéros des autres ne bougent pas), détaché de l'arbre.
      this.game = { ...game, nodes };
    }
    this.go(parent);
  };
}
