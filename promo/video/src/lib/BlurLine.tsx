// Entrée de texte par défaut (blur-slide, demos/typography/blur-slide/BlurSlide.tsx) :
// chaque mot suit un seul progrès p (outCubic) pour opacité, translateY et flou.
// Démo en 480×270 : corps 34, dy 40, flou 10, fenêtre de ligne 64 images, mot 0,32 de la fenêtre,
// écart 0,055 (titre) / 0,04 (sous-titre). Ici dy et flou sont proportionnels au corps.
import React from 'react';
import { E, seg } from './Motion';

export const BlurLine: React.FC<{
  text: string;
  frame: number; // image locale
  start: number; // début de la fenêtre de ligne
  span?: number; // durée de la fenêtre (64 dans la démo)
  gap?: number; // 0,055 titre / 0,04 sous-titre
  dyRatio?: number; // dy / corps : 40/34 titre, 26/14 réduit à ~1 pour le sous-titre
  fontSize: number;
  style?: React.CSSProperties;
  out?: number; // opacité de sortie (1 = visible)
}> = ({ text, frame, start, span = 64, gap = 0.055, dyRatio = 40 / 34, fontSize, style, out = 1 }) => {
  const tLine = Math.min(1, Math.max(0, (frame - start) / span));
  const words = text.split(' ');
  const blurMax = (10 / 34) * fontSize;
  const dy = dyRatio * fontSize;
  return (
    <div style={{ display: 'flex', flexWrap: 'wrap', columnGap: '0.28em', fontSize, opacity: out, ...style }}>
      {words.map((w, i) => {
        const p = seg(tLine, i * gap, i * gap + 0.32, E.outCubic);
        return (
          <span
            key={i}
            style={{
              display: 'inline-block',
              opacity: p,
              transform: `translateY(${(1 - p) * dy}px)`,
              filter: p < 0.999 ? `blur(${(1 - p) * blurMax}px)` : undefined,
            }}
          >
            {w}
          </span>
        );
      })}
    </div>
  );
};
