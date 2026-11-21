// Texte PGN d'une partie affichée : tags de l'en-tête, coups de l'arbre (variantes
// entre parenthèses, commentaires entre accolades, NAG en `$n`). Sert à enregistrer
// la partie (le backend relit ce PGN avec le lecteur de l'import), à la copier dans le
// presse-papiers et à l'exporter depuis la fenêtre Partie.

import type { Game, MoveNode } from "./types";

/** Tags rangés dans l'en-tête de la partie, écrits à part ; les autres viennent de `game.tags`. */
const HEADER_TAGS = new Set(["Event", "Site", "Date", "Round", "White", "Black", "Result", "ECO", "WhiteElo", "BlackElo", "SetUp", "FEN"]);
const LINE_WIDTH = 80;

const quote = (v: string) => `"${v.replace(/\\/g, "\\\\").replace(/"/g, '\\"')}"`;
const known = (s: string) => (s && s.trim() ? s.trim() : "?");
/** Un commentaire ne peut pas contenir d'accolade fermante. */
const comment = (c: string) => `{${c.replace(/}/g, ")")}}`;

/** Tags de la partie, dans l'ordre du PGN (les sept obligatoires d'abord). */
export function gameTags(game: Game): [string, string][] {
  const h = game.header;
  const tags: [string, string][] = [
    ["Event", known(h.event)],
    ["Site", known(h.site)],
    ["Date", h.date?.trim() || "????.??.??"],
    ["Round", known(h.round)],
    ["White", known(h.white)],
    ["Black", known(h.black)],
    ["Result", h.result || "*"],
  ];
  // Un code ECO déduit des coups n'est pas un tag : il serait figé dans la base.
  if (h.eco && !h.ecoDeduced) tags.push(["ECO", h.eco]);
  if (h.whiteElo > 0) tags.push(["WhiteElo", String(h.whiteElo)]);
  if (h.blackElo > 0) tags.push(["BlackElo", String(h.blackElo)]);
  if (game.fen) tags.push(["SetUp", "1"], ["FEN", game.fen]);
  for (const [k, v] of game.tags) if (!HEADER_TAGS.has(k)) tags.push([k, v]);
  return tags;
}

/** Jetons des coups : numéros, coups, NAG, commentaires, parenthèses, résultat. */
function moveTokens(nodes: MoveNode[], result: string, evals?: Map<number, string>): string[] {
  const out: string[] = [];
  for (const c of nodes[0]?.commentsAfter ?? []) out.push(comment(c));

  /** Une ligne à partir de `start`, en suivant la première suite ; les variantes d'un coup le suivent. */
  function line(start: number) {
    let needNumber = true;
    for (let n: number | undefined = start; n !== undefined; n = nodes[n].children[0]) {
      const node: MoveNode = nodes[n];
      for (const c of node.commentsBefore ?? []) {
        out.push(comment(c));
        needNumber = true;
      }
      if (node.white) out.push(`${node.number}.`);
      else if (needNumber) out.push(`${node.number}...`);
      out.push(node.san);
      needNumber = false;
      for (const nag of node.nags ?? []) out.push(`$${nag}`);
      // Évaluation de l'analyse : au début du premier commentaire, ou dans un commentaire à elle.
      const ev = evals?.get(n);
      const after = [...(node.commentsAfter ?? [])];
      if (ev !== undefined && !after.some((c) => c.includes("[%eval"))) {
        if (after.length) after[0] = `[%eval ${ev}] ${after[0]}`;
        else after.push(`[%eval ${ev}]`);
      }
      for (const c of after) {
        out.push(comment(c));
        needNumber = true;
      }
      // Variantes qui remplacent ce coup : écrites juste après lui.
      const p: number | null = node.parent;
      if (p !== null && nodes[p].children[0] === n) {
        for (const alt of nodes[p].children.slice(1)) {
          out.push("(");
          line(alt);
          out.push(")");
          needNumber = true;
        }
      }
    }
  }
  const first = nodes[0]?.children[0];
  if (first !== undefined) line(first);
  out.push(result || "*");
  return out;
}

/** Jetons réunis en lignes de 80 caractères ; `(` se colle au jeton suivant, `)` au précédent. */
function wrap(tokens: string[]): string {
  let text = "";
  let len = 0;
  let glue = false;
  for (const t of tokens) {
    if (t === ")") {
      text += t;
      len += 1;
      continue;
    }
    if (!glue && len > 0) {
      if (len + 1 + t.length > LINE_WIDTH) {
        text += "\n";
        len = 0;
      } else {
        text += " ";
        len += 1;
      }
    }
    text += t;
    len += t.length;
    glue = t === "(";
  }
  return text;
}

/**
 * La partie en PGN, terminée par une ligne vide. `evals` (export seulement) : `[%eval …]`
 * après les coups analysés de la ligne principale, par numéro de nœud.
 */
export function gamePgn(game: Game, evals?: Map<number, string>): string {
  const tags = gameTags(game)
    .map(([k, v]) => `[${k} ${quote(v)}]`)
    .join("\n");
  return `${tags}\n\n${wrap(moveTokens(game.nodes, game.header.result, evals))}\n\n`;
}

/** Évaluation écrite comme dans `[%eval …]`, du point de vue des Blancs : « 0.17 », « #-2 ». */
export function evalText(p: { cp?: number; mate?: number }): string | undefined {
  if (p.mate !== undefined) return `#${p.mate}`;
  if (p.cp !== undefined) return (p.cp / 100).toFixed(2);
  return undefined;
}
