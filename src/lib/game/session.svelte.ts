// Partie affichée dans la fenêtre principale : coup courant, orientation et
// déplacements dans l'arbre des coups. Partagée par l'échiquier, la notation,
// les menus, la barre d'outils et les raccourcis clavier.
//
// Un coup joué sur l'échiquier qui n'est pas dans la partie s'y ajoute en
// variante provisoire : en mémoire seulement, perdue en changeant de partie
// (l'enregistrement dans la base viendra avec l'éditeur, en phase 4).

import { endOfLine, lineFrom, visibleComments } from "$lib/chess/tree";
import { commentCommands, nagGroup, shapesCommands, withoutShapes } from "$lib/chess/notation";
import type { Arrow, Circle } from "$lib/components/board/Board.svelte";
import { STARTING_FEN, turnOf, type Color } from "$lib/chess/board";
import type { Game, LegalMove, MoveNode } from "$lib/chess/types";
import { t } from "$lib/i18n/index.svelte";

/** Menu des variantes ouvert : les suites possibles et celle mise en avant. */
export type VariationChoice = { options: number[]; index: number };

/** Partie sans en-tête, depuis une position (nouvelle partie, position saisie). */
export function blankGame(fen = STARTING_FEN, title = t("game.newGame")): Game {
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
      plycount: 0,
      hasError: false,
      annotations: 0,
      cadence: "classical",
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
  /** Signes, commentaires ou variantes changés par le menu de la notation (non enregistrés). */
  modified = $state(false);
  /** La partie contient des coups joués à la main ou des changements, non enregistrés. */
  readonly edited = $derived(this.modified || this.nodes.some((n) => n.provisional));
  /** Partie hors base (nouvelle partie, position saisie). */
  readonly blank = $derived(!!this.game && this.game.header.id < 0);
  /**
   * Variantes repliées, désignées par leur premier coup : seul ce coup reste
   * affiché (sous-variantes et commentaires masqués). Propre à la partie affichée.
   */
  folded = $state.raw<ReadonlySet<number>>(new Set());

  /** Affiche une nouvelle partie à sa position de départ (l'orientation est conservée). */
  load(game: Game | null) {
    this.game = game;
    this.current = 0;
    this.choice = null;
    this.modified = false;
    this.folded = new Set();
  }

  /**
   * Partie relue après son enregistrement : plus de coups provisoires ni de changements
   * en attente ; la position affichée est retrouvée en suivant les mêmes coups.
   */
  reload(game: Game) {
    const path: string[] = [];
    for (let n: number | null = this.current; n !== null && n > 0; n = this.nodes[n]?.parent ?? null) path.unshift(this.nodes[n].uci);
    this.load(game);
    let at = 0;
    for (const uci of path) {
      const next = game.nodes[at].children.find((c) => game.nodes[c].uci === uci);
      if (next === undefined) break;
      at = next;
    }
    this.current = at;
  }

  /**
   * Coups remplacés (annotations de l'analyse ajoutées) : la position affichée est
   * retrouvée en suivant les mêmes coups ; la partie est à enregistrer.
   */
  replaceNodes(nodes: MoveNode[]) {
    const game = this.game;
    if (!game) return;
    const folded = this.folded;
    this.reload({ ...game, nodes });
    this.folded = folded;
    this.modified = true;
  }

  /** En-tête modifié (fenêtre En-tête) : à enregistrer. */
  setHeader(header: Game["header"]) {
    if (!this.game) return;
    this.game = { ...this.game, header };
    this.modified = true;
  }

  go(n: number | null | undefined) {
    if (n !== null && n !== undefined && this.nodes[n]) {
      this.current = n;
      this.choice = null;
      this.reveal(n);
    }
  }

  // --- Repli des variantes ---

  /** Premier coup de la variante qui contient `n` (`null` : ligne principale). */
  variationStart(n: number): number | null {
    let x = n;
    let parent = this.nodes[x]?.parent ?? null;
    while (parent !== null && this.nodes[parent].children[0] === x) {
      x = parent;
      parent = this.nodes[x].parent;
    }
    return parent === null ? null : x;
  }

  /** Toutes les variantes de la partie, à tous les niveaux (premier coup de chacune). */
  private allVariations(): number[] {
    const out: number[] = [];
    for (const node of this.nodes) out.push(...node.children.slice(1));
    return out;
  }

  isFolded = (start: number) => this.folded.has(start);
  toggleFold = (start: number) => {
    const next = new Set(this.folded);
    if (!next.delete(start)) next.add(start);
    this.folded = next;
    // Le coup affiché ne doit pas disparaître : on revient au premier coup de la variante.
    if (next.has(start) && this.hidden(this.current)) this.go(start);
  };
  foldAll = () => {
    this.folded = new Set(this.allVariations());
    if (this.hidden(this.current)) {
      // Remonte jusqu'au coup visible le plus proche (premier coup d'une variante repliée ou ligne principale).
      let x: number | null = this.current;
      while (x !== null && this.hidden(x)) x = this.nodes[x].parent;
      this.go(x ?? 0);
    }
  };
  unfoldAll = () => {
    this.folded = new Set();
  };

  /** Le coup `n` est masqué par une variante repliée (son premier coup, lui, reste visible). */
  private hidden(n: number): boolean {
    if (this.folded.size === 0) return false;
    let x = n;
    let parent = this.nodes[x]?.parent ?? null;
    while (parent !== null) {
      const isStart = this.nodes[parent].children[0] !== x;
      if (isStart && x !== n && this.folded.has(x)) return true;
      x = parent;
      parent = this.nodes[x].parent;
    }
    return false;
  }

  /** Déplie les variantes qui masquent le coup `n` (navigation au clavier, arbre…). */
  private reveal(n: number) {
    if (this.folded.size === 0 || !this.hidden(n)) return;
    const next = new Set(this.folded);
    let x = n;
    let parent = this.nodes[x]?.parent ?? null;
    while (parent !== null) {
      if (x !== n) next.delete(x);
      x = parent;
      parent = this.nodes[x].parent;
    }
    this.folded = next;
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

  // --- Changements par le menu de la notation (en mémoire, non enregistrés) ---

  private edit(change: (nodes: MoveNode[]) => boolean | void) {
    const game = this.game;
    if (!game) return;
    const nodes = game.nodes.slice();
    if (change(nodes) === false) return;
    this.game = { ...game, nodes };
    this.modified = true;
  }

  /**
   * Ajoute ou retire un signe au coup `n`. Une appréciation (!, ?…) remplace la
   * précédente, une évaluation (±, =…) aussi ; les autres signes s'additionnent.
   */
  toggleNag(n: number, nag: number) {
    if (n <= 0) return;
    this.edit((nodes) => {
      const cur = nodes[n].nags ?? [];
      const group = nagGroup(nag);
      // □ : « seul coup » ($8) et « coup forcé » ($7) s'affichent pareil.
      const same = (x: number) => x === nag || (nag === 8 && x === 7);
      const had = cur.some(same);
      const kept = cur.filter((x) => (group === "other" ? !same(x) : nagGroup(x) !== group));
      const next = had ? kept : [...kept, nag];
      // L'appréciation reste collée au coup, avant les autres signes.
      next.sort((a, b) => Number(nagGroup(a) !== "move") - Number(nagGroup(b) !== "move"));
      nodes[n] = { ...nodes[n], nags: next };
    });
  }

  clearNags(n: number) {
    this.edit((nodes) => {
      if (!nodes[n]?.nags?.length) return false;
      nodes[n] = { ...nodes[n], nags: [] };
    });
  }

  /** Commentaire après le coup `n` (0 : avant le premier coup), sans les commandes `[%…]`. */
  commentAfter(n: number): string {
    return visibleComments(this.nodes[n]?.commentsAfter).join(" ");
  }

  /** Remplace le texte du commentaire ; flèches, cercles et horloge (`[%…]`) sont gardés. */
  setCommentAfter(n: number, text: string) {
    const t = text.replace(/\s+/g, " ").trim();
    if (t === this.commentAfter(n)) return;
    this.edit((nodes) => {
      const commands = commentCommands(nodes[n].commentsAfter);
      nodes[n] = { ...nodes[n], commentsAfter: [t, commands].filter(Boolean) };
    });
  }

  /** Le coup `n` porte le marqueur manuel « Diagramme » (`[#]` dans son commentaire après). */
  hasDiagram(n: number): boolean {
    return n > 0 && this.commentAfter(n).includes("[#]");
  }

  /** Pose ou retire `[#]` dans le commentaire après le coup `n`, le reste du texte est gardé. */
  toggleDiagram(n: number) {
    if (n <= 0) return;
    const text = this.commentAfter(n);
    this.setCommentAfter(n, this.hasDiagram(n) ? text.split("[#]").join(" ") : `${text} [#]`);
  }

  /**
   * Champ qui porte le commentaire « avant le coup n ». En PGN il est le même texte que le
   * commentaire après le coup précédent p, sauf quand des variantes s'impriment entre p et n.
   */
  private beforeTarget(n: number): { node: number; field: "commentsBefore" | "commentsAfter" } {
    const p = this.nodes[n]?.parent ?? null;
    if (p === null) return { node: 0, field: "commentsAfter" };
    // Commentaire « avant » déjà présent (partie importée) : c'est lui qu'on modifie.
    if (visibleComments(this.nodes[n].commentsBefore).length) return { node: n, field: "commentsBefore" };
    const isMain = this.nodes[p].children[0] === n;
    const pp = this.nodes[p].parent;
    const variantsAfterP = pp !== null && this.nodes[pp].children[0] === p && this.nodes[pp].children.length > 1;
    if (isMain && !variantsAfterP) return { node: p, field: "commentsAfter" };
    return { node: n, field: "commentsBefore" };
  }

  /** Commentaire avant le coup `n`, sans les commandes `[%…]`. */
  commentBefore(n: number): string {
    const { node, field } = this.beforeTarget(n);
    return visibleComments(this.nodes[node]?.[field]).join(" ");
  }

  /** Remplace le texte du commentaire avant le coup `n` ; commandes `[%…]` gardées. */
  setCommentBefore(n: number, text: string) {
    const t = text.replace(/\s+/g, " ").trim();
    if (t === this.commentBefore(n)) return;
    const { node, field } = this.beforeTarget(n);
    this.edit((nodes) => {
      const cur = nodes[node];
      const commands = commentCommands(cur[field]);
      const values = [t, commands].filter(Boolean);
      nodes[node] =
        field === "commentsBefore"
          ? { ...cur, commentsBefore: values.length ? values : undefined }
          : { ...cur, commentsAfter: values };
    });
  }

  /**
   * Flèches et cercles dessinés sur la position du coup `n` (0 : position de départ) :
   * rangés dans son commentaire en `[%cal …]` / `[%csl …]`, comme ChessBase et lichess,
   * donc enregistrés et exportés avec la partie. Le texte du commentaire est gardé.
   */
  setShapes(n: number, arrows: Arrow[], circles: Circle[]) {
    if (!this.nodes[n]) return;
    this.edit((nodes) => {
      const strip = (cs: string[] | undefined) => (cs ?? []).map(withoutShapes).filter(Boolean);
      const commands = shapesCommands(arrows, circles);
      const node = nodes[n];
      const before = node.commentsBefore ? strip(node.commentsBefore) : undefined;
      nodes[n] = { ...node, commentsBefore: before, commentsAfter: [...strip(node.commentsAfter), commands].filter(Boolean) };
    });
  }

  /** La variante qui contient le coup affiché monte d'un rang (au premier rang, elle devient la suite principale). */
  promoteVariation = () => {
    const s = this.variationStart(this.current);
    if (s === null) return;
    const p = this.nodes[s].parent as number;
    this.edit((nodes) => {
      const children = nodes[p].children.slice();
      const i = children.indexOf(s);
      [children[i - 1], children[i]] = [children[i], children[i - 1]];
      nodes[p] = { ...nodes[p], children };
    });
    if (this.folded.has(s)) this.toggleFold(s);
  };

  /** Supprime la variante qui contient le coup affiché ; on revient au coup qui la précède. */
  deleteVariation = () => {
    const s = this.variationStart(this.current);
    if (s === null) return;
    const p = this.nodes[s].parent as number;
    // Les nœuds restent dans le tableau (les numéros des autres ne bougent pas), détachés de l'arbre.
    this.edit((nodes) => {
      nodes[p] = { ...nodes[p], children: nodes[p].children.filter((c) => c !== s) };
    });
    this.go(p);
  };

  /** Supprime les coups qui suivent le coup affiché (suite et variantes). */
  deleteRemaining = () => {
    const n = this.current;
    this.edit((nodes) => {
      if (!nodes[n].children.length) return false;
      nodes[n] = { ...nodes[n], children: [] };
    });
  };

  /** Ce que contient la partie, pour le menu (actions de nettoyage possibles ou non). */
  contents() {
    let variations = false;
    let comments = false;
    let nags = false;
    for (const node of this.nodes) {
      variations ||= node.children.length > 1;
      comments ||= visibleComments(node.commentsAfter).length > 0 || visibleComments(node.commentsBefore).length > 0;
      nags ||= !!node.nags?.length;
      if (variations && comments && nags) break;
    }
    return { variations, comments, nags };
  }

  /** Nettoyage de toute la partie : variantes, commentaires (texte seulement) ou signes. */
  strip(what: "variations" | "comments" | "nags") {
    this.edit((nodes) => {
      let changed = false;
      nodes.forEach((node, i) => {
        if (what === "variations" && node.children.length > 1) {
          nodes[i] = { ...node, children: node.children.slice(0, 1) };
          changed = true;
        } else if (what === "nags" && node.nags?.length) {
          nodes[i] = { ...node, nags: [] };
          changed = true;
        } else if (what === "comments" && (node.commentsAfter?.length || node.commentsBefore?.length)) {
          const keep = (cs: string[] | undefined) => [commentCommands(cs)].filter(Boolean);
          nodes[i] = { ...node, commentsAfter: keep(node.commentsAfter), commentsBefore: keep(node.commentsBefore) };
          changed = true;
        }
      });
      return changed;
    });
    if (what === "variations") {
      this.folded = new Set();
      // Coup affiché dans une variante supprimée : retour au coup de la ligne principale d'où elle partait.
      const main = new Set(lineFrom(this.nodes, 0));
      let x: number | null = this.current;
      while (x !== null && !main.has(x)) x = this.nodes[x].parent;
      this.go(x ?? 0);
    }
  }
}
