// Parcours de l'arbre des coups pour l'affichage de la notation.
//
// Présentation (proche de Lichess) : la ligne principale en deux colonnes ; après
// un coup portant un commentaire ou des variantes, la grille s'interrompt pour
// afficher ces éléments en pleine largeur, puis reprend.

import type { MoveNode } from "./types";
import { commentText } from "./notation";

/** Ligne qui part de `start` en suivant toujours la première suite. */
export function lineFrom(nodes: MoveNode[], start: number): number[] {
  const out: number[] = [];
  let n: number | undefined = start;
  while (n !== undefined) {
    out.push(n);
    n = nodes[n].children[0];
  }
  return out;
}

/** Variantes qui remplacent le coup `n` (ses frères), s'il est la suite principale de son parent. */
export function alternatives(nodes: MoveNode[], n: number): number[] {
  const p = nodes[n].parent;
  if (p === null || nodes[p].children[0] !== n) return [];
  return nodes[p].children.slice(1);
}

/** Commentaires lisibles (sans les commandes `[%…]`), vides retirés. */
export const visibleComments = (cs: string[] | undefined) => (cs ?? []).map(commentText).filter(Boolean);

// --- Ligne principale --------------------------------------------------------------

export type MainBlock =
  | { kind: "row"; number: number; white: number | null; black: number | null }
  | { kind: "break"; after: number; comments: string[]; variations: number[] };

export function mainBlocks(nodes: MoveNode[]): MainBlock[] {
  const out: MainBlock[] = [];
  let row: Extract<MainBlock, { kind: "row" }> | null = null;
  for (const n of lineFrom(nodes, 0).slice(1)) {
    const node = nodes[n];
    // Commentaire « avant le coup » (après des variantes, ou importé tel quel) : il s'imprime
    // après les variantes du coup précédent, et le coup repart sur une nouvelle ligne.
    const before = visibleComments(node.commentsBefore);
    if (before.length) {
      out.push({ kind: "break", after: node.parent ?? 0, comments: before, variations: [] });
      row = null;
    }
    if (node.white || !row || row.black !== null || row.white === null) {
      row = { kind: "row", number: node.number, white: null, black: null };
      out.push(row);
    }
    if (node.white) row.white = n;
    else row.black = n;

    const comments = visibleComments(node.commentsAfter);
    const variations = alternatives(nodes, n);
    if (comments.length || variations.length) {
      out.push({ kind: "break", after: n, comments, variations });
      row = null; // le coup noir suivant repart sur une nouvelle ligne, après « … »
    }
  }
  return out;
}

// --- Variantes (texte continu) -----------------------------------------------------

export type LineItem =
  | { kind: "move"; node: number; prefix: string }
  | { kind: "comment"; text: string }
  | { kind: "variation"; start: number };

/**
 * Éléments d'une variante dans l'ordre de lecture : coups (avec numéro quand il le
 * faut), commentaires et sous-variantes. Un coup noir reprend son numéro (`7...`)
 * en tête de ligne et après un commentaire ou une sous-variante.
 * `firstAlternatives` : donner aussi les variantes du premier coup (ligne
 * principale en texte continu, où elles ne sont pas listées à part).
 */
export function lineItems(nodes: MoveNode[], start: number, firstAlternatives = false): LineItem[] {
  const items: LineItem[] = [];
  let needNumber = true;
  lineFrom(nodes, start).forEach((n, i) => {
    const node = nodes[n];
    for (const text of visibleComments(node.commentsBefore)) {
      items.push({ kind: "comment", text });
      needNumber = true;
    }
    const prefix = node.white ? `${node.number}.` : needNumber ? `${node.number}...` : "";
    items.push({ kind: "move", node: n, prefix });
    needNumber = false;
    for (const text of visibleComments(node.commentsAfter)) {
      items.push({ kind: "comment", text });
      needNumber = true;
    }
    // Les alternatives au premier coup sont les variantes sœurs, déjà listées à part.
    if (i > 0 || firstAlternatives) {
      for (const s of alternatives(nodes, n)) {
        items.push({ kind: "variation", start: s });
        needNumber = true;
      }
    }
  });
  return items;
}

/** Fin de la ligne qui passe par `n` (dernier coup en suivant la première suite). */
export const endOfLine = (nodes: MoveNode[], n: number) => lineFrom(nodes, n).at(-1) ?? n;
