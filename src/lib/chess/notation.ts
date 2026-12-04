// Mise en forme de la notation pour l'affichage : figurines, NAG, commentaires.
//
// Deux styles de figurines et de signes :
// - « unicode » : symboles Unicode standard (♘, ⩲, ⇆…), dessinés par Segoe UI Symbol ;
// - « figurinecb » : la police FigurineCB AriesSP de ChessBase, si elle est installée
//   (jamais fournie avec le programme). Ses signes occupent des caractères ordinaires
//   (¢ = roi, ƒ = initiative…) : ils sont marqués `cb` pour être affichés dans cette police.
//
// Les PGN exportés par ChessBase (Megabase…) écrivent leurs signes de commentaire avec
// des caractères Unicode privés U+E000 à U+E02F, qu'aucune police ne dessine : ils
// sont traduits ici (table reconstituée d'après les dessins de la police et le
// contexte des commentaires de 131 216 parties de la Megabase).

import { locale, t, type PlainKey } from "$lib/i18n/index.svelte";

export type FigurineStyle = "unicode" | "figurinecb";

/** Morceau de texte affiché ; `cb` : à dessiner avec la police FigurineCB. */
export type Part = { text: string; cb?: boolean; title?: string; diagram?: boolean };

/** Un signe : son équivalent Unicode, son caractère dans FigurineCB et son sens (clé de traduction). */
type Sign = { u: string; cb?: string; title: PlainKey };

const PIECES: Record<string, Sign> = {
  K: { u: "♔", cb: "¢", title: "notation.piece.king" },
  Q: { u: "♕", cb: "£", title: "notation.piece.queen" },
  R: { u: "♖", cb: "¦", title: "notation.piece.rook" },
  B: { u: "♗", cb: "¥", title: "notation.piece.bishop" },
  N: { u: "♘", cb: "¤", title: "notation.piece.knight" },
  P: { u: "♙", cb: "§", title: "notation.piece.pawn" },
};

/** SAN avec figurines (Unicode) à la place des initiales anglaises : `Nxe5` → `♘xe5`. */
export const figurine = (san: string) =>
  san.replace(/^[KQRBN]/, (p) => PIECES[p].u).replace(/=([QRBN])/, (_, p) => `=${PIECES[p].u}`);

// Les titres sont des clés (tables de module) : traduits au moment de l'affichage.
const signPart = (sign: Sign, style: FigurineStyle): Part =>
  style === "figurinecb" && sign.cb ? { text: sign.cb, cb: true, title: t(sign.title) } : { text: sign.u, title: t(sign.title) };

/** SAN découpé pour l'affichage : figurine de la pièce (et de la promotion), puis le reste. */
export function sanParts(san: string, style: FigurineStyle): Part[] {
  const parts: Part[] = [];
  let rest = san;
  if (/^[KQRBN]/.test(rest)) {
    parts.push(signPart(PIECES[rest[0]], style));
    rest = rest.slice(1);
  }
  const promo = rest.match(/=([QRBN])/);
  if (promo && promo.index !== undefined) {
    parts.push(
      { text: rest.slice(0, promo.index + 1) },
      signPart(PIECES[promo[1]], style),
      { text: rest.slice(promo.index + 2) },
    );
  } else {
    parts.push({ text: rest });
  }
  return parts.filter((p) => p.text);
}

/** `12. ♘f3` ou `12… ♘f6`, découpé pour l'affichage. */
export const moveParts = (number: number, white: boolean, san: string, style: FigurineStyle): Part[] => [
  { text: `${number}${white ? "." : "…"} ` },
  ...sanParts(san, style),
];

/** Le coup donne échec (ou mat). */
export const givesCheck = (san: string) => /[+#]$/.test(san);

// --- Signes ChessBase (caractères privés U+E000…) -------------------------------

const CB_SIGNS: Record<number, Sign> = {
  0xe000: { u: "=∞", cb: "©", title: "notation.sign.compensation" },
  // U+00AD (trait d'union conditionnel) porte le même dessin mais n'est jamais affiché.
  0xe001: { u: "♗♗", cb: "−", title: "notation.sign.twoBishops" },
  0xe002: { u: "♗♝", cb: "®", title: "notation.sign.oppositeBishops" },
  0xe003: { u: "♝♝", cb: "¯", title: "notation.sign.sameBishops" },
  0xe004: { u: "∟", cb: "ª", title: "notation.sign.with" },
  0xe007: { u: "∘∘", cb: "Þ", title: "notation.sign.doubledPawns" },
  0xe008: { u: "⇑", cb: "þ", title: "notation.sign.passedPawn" },
  0xe009: { u: "=", title: "notation.sign.equal" },
  0xe00a: { u: "±", cb: "±", title: "notation.sign.whiteAdvantage" },
  0xe00c: { u: "≤", cb: "‹", title: "notation.sign.worseIs" },
  0xe00d: { u: "∆", cb: "…", title: "notation.sign.withIdea" },
  0xe00e: { u: "≪", cb: "«", title: "notation.sign.queensideWing" },
  0xe00f: { u: "≫", cb: "»", title: "notation.sign.kingsideWing" },
  0xe010: { u: "∇", cb: "\u0081", title: "notation.sign.directedAgainst" },
  0xe012: { u: "↑", cb: "ƒ", title: "notation.sign.initiative" },
  0xe013: { u: "→", cb: "‚", title: "notation.sign.attack" },
  0xe017: { u: "⇆", cb: "„", title: "notation.sign.counterPlay" },
  0xe018: { u: "⇔", cb: "‘", title: "notation.sign.column" },
  0xe019: { u: "⇗", cb: "’", title: "notation.sign.diagonal" },
  0xe01a: { u: "∓", cb: "µ", title: "notation.sign.blackAdvantage" },
  0xe01c: { u: "⊕", cb: "“", title: "notation.sign.zeitnot" },
  0xe01d: { u: "⨀", cb: "‡", title: "notation.sign.zugzwang" },
  0xe01e: { u: "⊞", cb: "”", title: "notation.sign.centre" },
  0xe01f: { u: "⊥", cb: "¬", title: "notation.sign.endgame" },
  0xe020: { u: "⌓", cb: "¹", title: "notation.sign.betterIs" },
  0xe021: { u: "□", cb: "™", title: "notation.sign.onlyMove" },
  0xe023: { u: "○", cb: "†", title: "notation.sign.space" },
  0xe024: PIECES.K,
  0xe025: PIECES.Q,
  0xe026: PIECES.R,
  0xe027: PIECES.B,
  0xe028: PIECES.N,
  0xe029: PIECES.P,
  0xe02a: { u: "◦", cb: "•", title: "notation.sign.isolatedPawn" },
  0xe02d: { u: "⟳", cb: "‰", title: "notation.sign.developmentLead" },
  0xe02e: { u: "⩱", cb: "³", title: "notation.sign.blackSlightlyBetter" },
  0xe02f: { u: "⩲", cb: "²", title: "notation.sign.whiteSlightlyBetter" },
};
/** Marqueurs sans dessin (début d'un second texte dans une autre langue). */
const CB_HIDDEN = new Set([0xe022]);

const PRIVATE = /[-]/;
const PRIVATE_ALL = /[-]/g;

// Lettres de pièces écrites dans la langue de l'interface -> lettre anglaise (comme `piece_letter` côté impression).
const PIECE_LETTERS: Record<string, Record<string, string>> = {
  fr: { R: "K", D: "Q", T: "R", F: "B", C: "N" },
  en: { K: "K", Q: "Q", R: "R", B: "B", N: "N" },
  tr: { Ş: "K", V: "Q", K: "R", F: "B", A: "N" },
};
const MOVE_AFTER = /^(?:x?[a-h][1-8]|[a-h1-8]x?[a-h][1-8])/;

/** Texte libre : les coups cités avec des lettres de pièces (`Cc5+`, `5...Fe7`) montrés en figurines. */
function proseParts(text: string, style: FigurineStyle): Part[] {
  const letters = PIECE_LETTERS[locale()] ?? PIECE_LETTERS.en;
  const parts: Part[] = [];
  let buf = "";
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    const e = letters[c];
    const prevOk = i === 0 || !/\p{L}/u.test(text[i - 1]);
    if (e && prevOk && MOVE_AFTER.test(text.slice(i + 1))) {
      if (buf) parts.push({ text: buf });
      buf = "";
      parts.push(signPart(PIECES[e], style));
    } else buf += c;
  }
  if (buf) parts.push({ text: buf });
  return parts;
}

/** Texte de commentaire découpé : signes ChessBase traduits, le reste tel quel. */
export function commentParts(text: string, style: FigurineStyle): Part[] {
  // `[#]` : marqueur « Diagramme », montré par une petite icône à la place du texte.
  if (text.includes("[#]"))
    return text.split("[#]").flatMap((s, i) => [
      ...(i ? [{ text: "", diagram: true, title: t("notation.diagram") }] : []),
      ...(s ? commentParts(s, style) : []),
    ]);
  if (!PRIVATE.test(text)) return proseParts(text, style);
  const parts: Part[] = [];
  let last = 0;
  for (const m of text.matchAll(PRIVATE_ALL)) {
    const i = m.index ?? 0;
    if (i > last) parts.push(...proseParts(text.slice(last, i), style));
    last = i + m[0].length;
    const code = m[0].codePointAt(0) ?? 0;
    if (CB_HIDDEN.has(code)) continue;
    const sign = CB_SIGNS[code];
    parts.push(
      sign
        ? signPart(sign, style)
        : { text: "◇", title: t("notation.cb.unknown", { code: code.toString(16).toUpperCase() }) },
    );
  }
  if (last < text.length) parts.push(...proseParts(text.slice(last), style));
  return parts;
}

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
const OTHER_NAGS: Record<number, Sign> = {
  7: { u: "□", cb: "™", title: "notation.sign.forcedMove" },
  8: { u: "□", cb: "™", title: "notation.sign.onlyMove" },
  10: { u: "=", title: "notation.sign.equal" },
  11: { u: "=", title: "notation.sign.equalCalm" },
  12: { u: "=", title: "notation.sign.equalActive" },
  13: { u: "∞", cb: "÷", title: "notation.sign.unclear" },
  14: { u: "⩲", cb: "²", title: "notation.sign.whiteSlight" },
  15: { u: "⩱", cb: "³", title: "notation.sign.blackSlight" },
  16: { u: "±", cb: "±", title: "notation.sign.whiteAdv" },
  17: { u: "∓", cb: "µ", title: "notation.sign.blackAdv" },
  18: { u: "+−", title: "notation.sign.whiteDecisive" },
  19: { u: "−+", title: "notation.sign.blackDecisive" },
  22: { u: "⨀", cb: "‡", title: "notation.sign.zugzwang" },
  23: { u: "⨀", cb: "‡", title: "notation.sign.zugzwang" },
  32: { u: "⟳", cb: "‰", title: "notation.sign.developmentLead" },
  33: { u: "⟳", cb: "‰", title: "notation.sign.developmentLead" },
  36: { u: "↑", cb: "ƒ", title: "notation.sign.initiative" },
  37: { u: "↑", cb: "ƒ", title: "notation.sign.initiative" },
  40: { u: "→", cb: "‚", title: "notation.sign.attack" },
  41: { u: "→", cb: "‚", title: "notation.sign.attack" },
  44: { u: "=∞", cb: "©", title: "notation.sign.compensation" },
  45: { u: "=∞", cb: "©", title: "notation.sign.compensation" },
  132: { u: "⇆", cb: "„", title: "notation.sign.counterPlay" },
  133: { u: "⇆", cb: "„", title: "notation.sign.counterPlay" },
  138: { u: "⊕", cb: "“", title: "notation.sign.zeitnot" },
  139: { u: "⊕", cb: "“", title: "notation.sign.zeitnot" },
  140: { u: "∆", cb: "…", title: "notation.sign.withIdea" },
  141: { u: "∇", cb: "\u0081", title: "notation.sign.directedAgainst" },
  142: { u: "⌓", cb: "¹", title: "notation.sign.betterIs" },
  143: { u: "≤", cb: "‹", title: "notation.sign.worseIs" },
  144: { u: "=", title: "notation.sign.equivalent" },
  145: { u: "RR", title: "notation.sign.editorial" },
  146: { u: "N", title: "notation.sign.novelty" },
};

// --- Signes proposés par le menu de la notation ---

/** Appréciations du coup ($1 à $6), dans l'ordre de ChessBase. */
export const MOVE_NAG_CODES = [1, 2, 3, 4, 5, 6];
/** Évaluations de la position, des Blancs gagnants aux Noirs gagnants. */
export const POSITION_NAG_CODES = [18, 16, 14, 10, 13, 44, 15, 17, 19];
/** Autres signes courants : seul coup, meilleur est, avec l'idée, nouveauté, initiative, attaque… */
export const OTHER_NAG_CODES = [8, 142, 140, 141, 146, 36, 40, 132, 32, 22, 138];

const MOVE_NAG_TITLES: Record<number, PlainKey> = {
  1: "notation.move.good",
  2: "notation.move.mistake",
  3: "notation.move.brilliant",
  4: "notation.move.blunder",
  5: "notation.move.interesting",
  6: "notation.move.dubious",
};

/** Groupe d'un NAG : un coup n'a qu'une appréciation et qu'une évaluation de position. */
export function nagGroup(n: number): "move" | "position" | "other" {
  if (n >= 1 && n <= 6) return "move";
  if ((n >= 10 && n <= 19) || n === 44 || n === 45) return "position";
  return "other";
}

/** Symbole et sens d'un NAG, pour le menu (`kind` : couleur des appréciations). */
export function nagSign(n: number, style: FigurineStyle = "unicode"): Part & { kind?: MoveNag["kind"] } {
  const move = MOVE_NAGS[n];
  if (move) return { text: move.symbol, title: t(MOVE_NAG_TITLES[n]), kind: move.kind };
  const other = OTHER_NAGS[n];
  return other ? signPart(other, style) : { text: `$${n}`, title: t("notation.nag.unknown", { n }) };
}

/** Sépare les NAG d'un coup : appréciation (une seule, la première) et autres symboles. */
export function splitNags(
  nags: number[] | undefined,
  style: FigurineStyle = "unicode",
): {
  move: MoveNag | null;
  others: Part[];
} {
  let move: MoveNag | null = null;
  const others: Part[] = [];
  for (const n of nags ?? []) {
    if (MOVE_NAGS[n] && !move) move = MOVE_NAGS[n];
    else if (OTHER_NAGS[n]) others.push(signPart(OTHER_NAGS[n], style));
    else others.push({ text: `$${n}`, title: t("notation.nag.unknown", { n }) });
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

/** Commandes `[%…]` des commentaires (flèches, cercles, horloge), réunies ; `""` s'il n'y en a pas. */
export const commentCommands = (cs: string[] | undefined) =>
  (cs ?? []).flatMap((c) => c.match(/\[%[^\]]*\]/g) ?? []).join(" ");

const BRUSH_LETTERS: Record<Brush, string> = { green: "G", red: "R", blue: "B", yellow: "Y" };

/** Retire d'un commentaire ses flèches et cercles (`[%cal …]`, `[%csl …]`). */
export const withoutShapes = (c: string) =>
  c
    .replace(/\[%(cal|csl)\s+[^\]]*\]/g, "")
    .replace(/\s+/g, " ")
    .trim();

/** Commandes `[%cal …] [%csl …]` qui décrivent ces flèches et cercles ("" s'il n'y en a pas). */
export function shapesCommands(arrows: { from: string; to: string; brush?: Brush }[], circles: { square: string; brush?: Brush }[]): string {
  const letter = (b: Brush | undefined) => BRUSH_LETTERS[b ?? "green"];
  const out: string[] = [];
  if (arrows.length) out.push(`[%cal ${arrows.map((a) => letter(a.brush) + a.from + a.to).join(",")}]`);
  if (circles.length) out.push(`[%csl ${circles.map((c) => letter(c.brush) + c.square).join(",")}]`);
  return out.join(" ");
}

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

// --- Fins de partie ---

/**
 * Codes de fin de partie envoyés par le Rust (`end` des coups légaux, de l'analyse
 * du moteur et de l'analyse de partie) : ce sont des codes comparés par le code,
 * restés en français ; le texte affiché vient du catalogue.
 */
const END_KEYS: Record<string, PlainKey> = {
  mat: "notation.end.mate",
  pat: "notation.end.stalemate",
  nulle: "notation.end.draw",
  "matériel insuffisant": "notation.end.insufficient",
};

/** Texte d'une fin de partie (`mat`, `pat`…) dans la langue en vigueur. */
export const endText = (end: string): string => (END_KEYS[end] ? t(END_KEYS[end]) : end);
