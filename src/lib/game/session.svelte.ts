// Partie affichée dans la fenêtre principale : coup courant, orientation et
// déplacements dans l'arbre des coups. Partagée par l'échiquier, la notation,
// les menus, la barre d'outils et les raccourcis clavier.

import { endOfLine } from "$lib/chess/tree";
import type { Color } from "$lib/chess/board";
import type { Game, MoveNode } from "$lib/chess/types";

export class GameSession {
  game = $state.raw<Game | null>(null);
  /** Nœud affiché (0 = position de départ). */
  current = $state(0);
  orientation = $state<Color>("white");

  readonly nodes: MoveNode[] = $derived(this.game?.nodes ?? []);
  readonly node: MoveNode | null = $derived(this.nodes[this.current] ?? this.nodes[0] ?? null);
  readonly atStart = $derived(this.current === 0);
  readonly atEnd = $derived(!this.node || this.node.children.length === 0);

  /** Affiche une nouvelle partie à sa position de départ (l'orientation est conservée). */
  load(game: Game | null) {
    this.game = game;
    this.current = 0;
  }

  go(n: number | null | undefined) {
    if (n !== null && n !== undefined && this.nodes[n]) this.current = n;
  }
  start = () => this.go(0);
  back = () => this.go(this.node?.parent);
  forward = () => this.go(this.node?.children[0]);
  end = () => {
    if (this.game) this.go(endOfLine(this.nodes, this.current));
  };

  /** Variante voisine au même coup (frère précédent ou suivant). */
  sibling(delta: number) {
    const node = this.node;
    if (!node || node.parent === null) return;
    const siblings = this.nodes[node.parent].children;
    const i = siblings.indexOf(this.current) + delta;
    if (i >= 0 && i < siblings.length) this.current = siblings[i];
  }

  flip = () => {
    this.orientation = this.orientation === "white" ? "black" : "white";
  };
}
