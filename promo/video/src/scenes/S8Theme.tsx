// Plan 8 — Thèmes (theme-switch-moves · theme-sweep-toggle, demos/interaction/theme-switch-moves/ThemeSweepToggle.tsx).
// Repris : pause 14 images, balayage 38 images Easing.out(poly(3)) d'un bord incliné à 15° qui dépasse
// de SLANT+40 px, ligne lumineuse 4 px + halo 18 px qui s'éteint en fin de balayage, « asseoir » par
// une échelle 0,985→1 (valeur conseillée pour le réel), puis immobilité.
// Adaptations : deux vraies captures de la même fenêtre (Q1, mise en page identique) ; on passe du
// sombre au clair (couche claire révélée).
import React from 'react';
import { AbsoluteFill, Easing, Img, interpolate, staticFile } from 'remotion';
import { BlurLine } from '../lib/BlurLine';
import { useShotFrame } from '../lib/Shot';
import { C, FONT } from '../theme';
import type { Texts } from '../texts';

const CL = { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' } as const;
export const SWEEP0 = 8, SWEEP1 = 46, SETTLE1 = 58; // pause initiale réduite (14 → 8) pour laisser l'état clair immobile
const SLANT = 1080 * Math.tan((15 * Math.PI) / 180);
const Z = 1; // fenêtre entière (évite de tronquer les libellés)

export const S8Theme: React.FC<{ t: Texts }> = ({ t }) => {
  const f = useShotFrame();
  const p = interpolate(f, [SWEEP0, SWEEP1], [-20, 1920 + SLANT + 40], { easing: Easing.out(Easing.poly(3)), ...CL });
  const settle = interpolate(f, [SWEEP1, SWEEP1 + 1, SETTLE1], [1, 0.985, 1], { easing: Easing.out(Easing.cubic), ...CL });
  const lineOp = interpolate(f, [SWEEP0, SWEEP0 + 4, SWEEP1 - 4, SWEEP1 + 2], [0, 1, 1, 0], CL);
  const sweeping = f >= SWEEP0 && f < SWEEP1 + 2;
  const view: React.CSSProperties = { position: 'absolute', width: 1920, height: 1080, transform: `scale(${Z})`, transformOrigin: '50% 50%' };
  return (
    <AbsoluteFill style={{ overflow: 'hidden', background: C.bgApp, fontFamily: FONT }}>
      <Img src={staticFile('textures/partie-apres-2x.png')} style={view} />
      <AbsoluteFill style={{ clipPath: `polygon(0 0, ${p}px 0, ${p - SLANT}px 1080px, 0 1080px)`, transform: `scale(${settle})`, transformOrigin: '50% 50%' }}>
        <Img src={staticFile('textures/partie-apres-clair-2x.png')} style={view} />
      </AbsoluteFill>
      {sweeping && (
        <div style={{ position: 'absolute', left: p - SLANT / 2 - 2, top: -80, width: 4, height: 1240, background: '#fff', boxShadow: '0 0 18px 4px rgba(255,255,255,0.75)', transform: 'rotate(15deg)', opacity: lineOp }} />
      )}
      <div style={{ position: 'absolute', right: 80, bottom: 80, padding: '26px 40px 30px', borderRadius: 14, background: 'rgba(20,21,23,0.88)', border: `1px solid ${C.border}`, boxShadow: '0 20px 60px rgba(0,0,0,0.45)', opacity: interpolate(f, [2, 10], [0, 1], CL) }}>
        <BlurLine text={t.s8Title} frame={f} start={4} fontSize={80} style={{ fontWeight: 700, color: C.text, letterSpacing: '-0.03em', lineHeight: 1.05 }} />
      </div>
    </AbsoluteFill>
  );
};
