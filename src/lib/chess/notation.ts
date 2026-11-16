// Mise en forme de la notation pour l'affichage.

const FIGURINES: Record<string, string> = { K: "♔", Q: "♕", R: "♖", B: "♗", N: "♘" };

/** SAN avec figurines à la place des initiales anglaises : `Nxe5` → `♘xe5`, `e8=Q` → `e8=♕`. */
export const figurine = (san: string) =>
  san.replace(/^[KQRBN]/, (p) => FIGURINES[p]).replace(/=([QRBN])/, (_, p) => `=${FIGURINES[p]}`);

/** Le coup donne échec (ou mat). */
export const givesCheck = (san: string) => /[+#]$/.test(san);
