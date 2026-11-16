// Vérifie les contrastes WCAG des paires texte/fond définies dans src/app.css.
// Usage : node scripts/check-contrast.mjs   (code de sortie 1 si une paire échoue)
import { readFileSync } from "node:fs";

const css = readFileSync(new URL("../src/app.css", import.meta.url), "utf8");

function block(selector) {
  const i = css.indexOf(selector + " {");
  const start = css.indexOf("{", i) + 1;
  return css.slice(start, css.indexOf("\n}", start));
}

function tokens(text) {
  const out = {};
  for (const m of text.matchAll(/--([\w-]+):\s*(#[0-9a-fA-F]{6})/g)) out[m[1]] = m[2];
  return out;
}

const dark = tokens(block('[data-theme="dark"]'));
const light = { ...dark, ...tokens(block('[data-theme="light"]')) };

const lum = (hex) => {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const f = (c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
};
const ratio = (a, b) => {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
};

// [texte, fonds, seuil] — 4.5 = texte normal (AA), 3 = éléments non textuels / gros texte.
const pairs = [
  ["text-primary", ["bg-app", "bg-surface", "bg-elevated", "bg-hover", "bg-selected"], 4.5],
  ["text-secondary", ["bg-app", "bg-surface", "bg-elevated", "bg-hover", "bg-selected"], 4.5],
  ["text-muted", ["bg-app", "bg-surface", "bg-elevated", "bg-input"], 4.5],
  ["accent", ["bg-app", "bg-surface", "bg-elevated", "bg-input"], 4.5],
  ["text-on-accent", ["accent-solid", "accent-solid-hover", "danger-solid"], 4.5],
  ["success", ["bg-surface", "bg-elevated"], 4.5],
  ["warning", ["bg-surface", "bg-elevated"], 4.5],
  ["danger", ["bg-surface", "bg-elevated"], 4.5],
  ["nag-brilliant", ["bg-surface", "bg-selected"], 4.5],
  ["nag-good", ["bg-surface", "bg-selected"], 4.5],
  ["nag-interesting", ["bg-surface", "bg-selected"], 4.5],
  ["nag-dubious", ["bg-surface", "bg-selected"], 4.5],
  ["nag-mistake", ["bg-surface", "bg-selected"], 4.5],
  ["nag-blunder", ["bg-surface", "bg-selected"], 4.5],
  ["border-strong", ["bg-surface", "bg-input"], 3],
  ["focus-ring", ["bg-app", "bg-surface", "bg-elevated"], 3],
];

let failures = 0;
for (const [name, theme] of [["sombre", dark], ["clair", light]]) {
  console.log(`\nThème ${name}`);
  for (const [fg, bgs, min] of pairs) {
    const cells = bgs.map((bg) => {
      const r = ratio(theme[fg], theme[bg]);
      const ok = r >= min;
      if (!ok) failures++;
      return `${bg} ${r.toFixed(2)}${ok ? "" : " ✗"}`;
    });
    console.log(`  ${fg.padEnd(16)} (≥${min})  ${cells.join(" · ")}`);
  }
}
console.log(failures ? `\n${failures} paire(s) sous le seuil` : "\nToutes les paires respectent le seuil");
process.exit(failures ? 1 : 0);
