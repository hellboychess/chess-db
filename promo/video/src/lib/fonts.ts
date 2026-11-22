// Chargement des polices locales avant le rendu (Inter du logiciel + Cascadia Mono).
import { continueRender, delayRender, staticFile } from 'remotion';

let started = false;
export const loadFonts = () => {
  if (started || typeof document === 'undefined') return;
  started = true;
  const handle = delayRender('polices', { timeoutInMilliseconds: 120000 });
  const faces = [
    new FontFace('Inter', `url(${staticFile('fonts/inter-latin.woff2')}) format('woff2')`, { weight: '100 900' }),
    new FontFace('Inter', `url(${staticFile('fonts/inter-latin-ext.woff2')}) format('woff2')`, {
      weight: '100 900',
      unicodeRange: 'U+0100-02AF, U+0304, U+0308, U+0329, U+1E00-1E9F, U+1EF2-1EFF, U+2020, U+20A0-20AB, U+20AD-20C0, U+2113, U+2C60-2C7F, U+A720-A7FF',
    }),
    new FontFace('Cascadia Mono', `url(${staticFile('fonts/CascadiaMono.ttf')}) format('truetype')`, { weight: '200 700' }),
  ];
  Promise.all(faces.map((f) => f.load().then((l) => document.fonts.add(l))))
    .then(() => continueRender(handle))
    .catch((e) => {
      console.error(e);
      continueRender(handle);
    });
};
