// Mise en forme de la notation pour l'affichage : figurines, NAG, commentaires.

const FIGURINES: Record<string, string> = { K: "♔", Q: "♕", R: "♖", B: "♗", N: "♘" };

/** SAN avec figurines à la place des initiales anglaises : `Nxe5` → `♘xe5`, `e8=Q` → `e8=♕`. */
export const figurine = (san: string) =>
  san.replace(/^[KQRBN]/, (p) => FIGURINES[p]).replace(/=([QRBN])/, (_, p) => `=${FIGURINES[p]}`);

/** Le coup donne échec (ou mat). */
export const givesCheck = (san: string) => /[+#]$/.test(san);

// --- NAG (Numeric Annotation Glyphs) -----------------------------------------

/** Appréciation du coup ($1 à $6) : collée au coup, en couleur. */
export type MoveNag = { symbol: string; kind: "good" | "mistake" | "brilliant" | "blunder" | "interesting" | "dubious" };
const MOVE_NAGS: Record<number, MoveNag> = {
  1: { symbol: "!", kind: "good" },
  2: { symbol: "?", kind: "mistake" },
  3: { symbol: "!!", kind: "brilliant" },
  4: { symbol: "??", kind: "blunder" },
  5: { symbol: "!?", kind: "interesting" },
  6: { symbol: "?!", kind: "dubious" },
};

/** Autres NAG courants (évaluation de la position, idées) : symboles usuels des livres. */
const OTHER_NAGS: Record<number, { symbol: string; title: string }> = {
  7: { symbol: "□", title: "Coup forcé" },
  10: { symbol: "=", title: "Égalité" },
  13: { symbol: "∞", title: "Position incertaine" },
  14: { symbol: "⩲", title: "Léger avantage blanc" },
  15: { symbol: "⩱", title: "Léger avantage noir" },
  16: { symbol: "±", title: "Avantage blanc" },
  17: { symbol: "∓", title: "Avantage noir" },
  18: { symbol: "+−", title: "Avantage décisif blanc" },
  19: { symbol: "−+", title: "Avantage décisif noir" },
  22: { symbol: "⨀", title: "Zugzwang" },
  23: { symbol: "⨀", title: "Zugzwang" },
  32: { symbol: "⟳", title: "Avance de développement" },
  33: { symbol: "⟳", title: "Avance de développement" },
  36: { symbol: "↑", title: "Initiative" },
  37: { symbol: "↑", title: "Initiative" },
  40: { symbol: "→", title: "Attaque" },
  41: { symbol: "→", title: "Attaque" },
  44: { symbol: "=∞", title: "Compensation" },
  45: { symbol: "=∞", title: "Compensation" },
  132: { symbol: "⇆", title: "Contre-jeu" },
  133: { symbol: "⇆", title: "Contre-jeu" },
  138: { symbol: "⊕", title: "Zeitnot" },
  139: { symbol: "⊕", title: "Zeitnot" },
  140: { symbol: "∆", title: "Avec l'idée" },
  142: { symbol: "⌓", title: "Meilleur est" },
  145: { symbol: "RR", title: "Remarque de la rédaction" },
  146: { symbol: "N", title: "Nouveauté" },
};

/** Sépare les NAG d'un coup : appréciation (une seule, la première) et autres symboles. */
export function splitNags(nags: number[] | undefined): {
  move: MoveNag | null;
  others: { symbol: string; title: string }[];
} {
  let move: MoveNag | null = null;
  const others: { symbol: string; title: string }[] = [];
  for (const n of nags ?? []) {
    if (MOVE_NAGS[n] && !move) move = MOVE_NAGS[n];
    else others.push(OTHER_NAGS[n] ?? { symbol: `$${n}`, title: `Annotation ${n}` });
  }
  return { move, others };
}

// --- Commentaires --------------------------------------------------------------

export type Brush = "green" | "red" | "blue" | "yellow";
const BRUSHES: Record<string, Brush> = { G: "green", R: "red", B: "blue", Y: "yellow" };

/** Texte lisible d'un commentaire : sans les commandes `[%…]` (flèches, horloge, évaluation). */
export const commentText = (c: string) =>
  c
    .replace(/\[%[^\]]*\]/g, " ")
    .replace(/\s+/g, " ")
    .trim();

/** Flèches (`[%cal Ge2e4,Rd1d8]`) et cercles (`[%csl Ra4]`) décrits dans des commentaires. */
export function commentShapes(comments: string[] | undefined) {
  const arrows: { from: string; to: string; brush: Brush }[] = [];
  const circles: { square: string; brush: Brush }[] = [];
  for (const c of comments ?? []) {
    for (const m of c.matchAll(/\[%(cal|csl)\s+([^\]]*)\]/g)) {
      for (const item of m[2].split(",")) {
        const t = item.trim();
        const brush = BRUSHES[t[0]];
        if (!brush) continue;
        if (m[1] === "cal" && /^[GRBY][a-h][1-8][a-h][1-8]$/.test(t)) {
          arrows.push({ from: t.slice(1, 3), to: t.slice(3, 5), brush });
        } else if (m[1] === "csl" && /^[GRBY][a-h][1-8]$/.test(t)) {
          circles.push({ square: t.slice(1, 3), brush });
        }
      }
    }
  }
  return { arrows, circles };
}
