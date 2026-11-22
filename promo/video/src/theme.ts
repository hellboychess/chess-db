// Jetons visuels repris de src/app.css de Chess DB (style A « Salle d'analyse », SPEC.md § 2 et § 4).
export const C = {
  bgApp: '#141517',
  bgDeep: '#0d0e10',
  bgSurface: '#1c1d20',
  bgElevated: '#25272b',
  bgInput: '#17181b',
  border: '#34373c',
  text: '#e7e5e1',
  text2: '#b3b0a9',
  muted: '#96938b',
  accent: '#6aa5e6',
  accentSolid: '#2d6ab0',
  rapid: '#4fb7a0',
  blitz: '#e5964a',
  nagBlunder: '#f27a72',
  nagMistake: '#e8a53c',
  nagGood: '#72c46f',
  squareLight: '#ecdab9',
  squareDark: '#ae8a68',
};
export const FONT = "'Inter', 'Segoe UI Symbol', system-ui, sans-serif";
export const MONO = "'Cascadia Mono', Consolas, monospace";
// Courbe du logiciel (--ease) : cubic-bezier(0.2, 0.8, 0.2, 1)
export const APP_EASE: [number, number, number, number] = [0.2, 0.8, 0.2, 1];
