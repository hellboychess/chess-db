// Plan 2 — La base (crane-rise-reveal, demos/opening/crane-rise-reveal/CraneRiseReveal.tsx).
// Gros plan ×3,2 sur une ligne, montée Easing.out(quad) sur 100 images jusqu'à la page entière,
// impulsion de ligne quand le bord haut du champ franchit le haut d'une ligne (4 images montée, 18 descente).
// Adaptation fond sombre : l'impulsion éclaircit (accent) au lieu d'assombrir (« ce qui se voit », cf. carte).
// Q2 : la ligne de départ est doublée par une capture 4x, fondue pendant la montée.
import React from 'react';
import { AbsoluteFill, Easing, Img, interpolate, staticFile } from 'remotion';
import { BlurLine } from '../lib/BlurLine';
import { useShotFrame } from '../lib/Shot';
import { C, FONT, MONO } from '../theme';
import type { Texts } from '../texts';
import layout from '../liste-elo-layout.json';

export const HOLD = 30; // la carte demande ≥ 20 images ; +10 pour lire la ligne
export const MOVE_END = HOLD + 100;
const ease = Easing.out(Easing.quad);
const S0 = 3.2;
const ROWS = (layout['[role=row]'] as { y: number; h: number }[]).filter((r) => r.y > 140);
const SEL = { x: 0, y: 919.4, w: 1568.6, h: 22 }; // ligne choisie (Carlsen – Anand), capture 4x
const F0 = { x: 380, y: SEL.y + SEL.h / 2 };
const F1 = { x: 960, y: 540 };

const camAt = (f: number) => {
  const e = ease(Math.min(1, Math.max(0, (f - HOLD) / (MOVE_END - HOLD))));
  const s = S0 + (1 - S0) * e;
  const fx = F0.x + (F1.x - F0.x) * e;
  const fy = F0.y + (F1.y - F0.y) * e;
  return { s, tx: 960 - fx * s, ty: 540 - fy * s, visTop: fy - 540 / s };
};
const triggers = ROWS.map((r) => {
  for (let f = HOLD; f <= MOVE_END; f++) if (camAt(f).visTop <= r.y + 1) return f;
  return MOVE_END;
});

export const S2Base: React.FC<{ t: Texts }> = ({ t }) => {
  const f = useShotFrame();
  const { s, tx, ty } = camAt(f);
  const hiRes = interpolate(s, [1.9, 2.4], [0, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' });
  const textStart = MOVE_END - 50;
  const scrim = interpolate(f, [MOVE_END - 58, MOVE_END - 34], [0, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' });
  return (
    <AbsoluteFill style={{ background: C.bgApp, overflow: 'hidden' }}>
      <div style={{ position: 'absolute', width: 1920, height: 1080, transformOrigin: '0 0', transform: `translate(${tx}px, ${ty}px) scale(${s})` }}>
        <Img src={staticFile('textures/liste-elo-2x.png')} style={{ position: 'absolute', width: 1920, height: 1080 }} />
        {hiRes > 0 && (
          <Img src={staticFile('textures/liste-ligne-4x.png')} style={{ position: 'absolute', left: SEL.x, top: SEL.y, width: SEL.w, height: SEL.h, opacity: hiRes }} />
        )}
        {ROWS.map((r, i) => {
          const op = interpolate(f, [triggers[i], triggers[i] + 4, triggers[i] + 22], [0, 0.14, 0], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' });
          if (op <= 0.001) return null;
          return <div key={i} style={{ position: 'absolute', left: 0, top: r.y, width: 1570, height: r.h, background: C.accent, opacity: op }} />;
        })}
      </div>
      {/* Bandeau de lecture : le texte doit être lu, il passe sur un voile (Q11). */}
      <AbsoluteFill style={{ background: 'linear-gradient(0deg, rgba(13,14,16,0.96) 0%, rgba(13,14,16,0.9) 30%, rgba(13,14,16,0) 56%)', opacity: scrim }} />
      <div style={{ position: 'absolute', left: 120, bottom: 110, fontFamily: FONT }}>
        <BlurLine text={t.s2Label} frame={f} start={textStart} gap={0.04} dyRatio={0.8} fontSize={34} style={{ fontFamily: MONO, color: C.accent, letterSpacing: '0.12em', textTransform: 'uppercase', marginBottom: 22 }} />
        <BlurLine text={t.s2Title} frame={f} start={textStart + 8} fontSize={88} style={{ fontWeight: 700, color: C.text, letterSpacing: '-0.03em', lineHeight: 1.05 }} />
      </div>
    </AbsoluteFill>
  );
};
