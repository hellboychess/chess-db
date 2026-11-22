// Plan 9 — Fin (logo-shrink-wordmark-lockup, demos/outro/logo-shrink-wordmark-lockup/LogoShrinkWordmarkLockup.tsx).
// Repris (coordonnées de conception 480×270, ×4) : resserrement 5,4→1 inOutCubic (t 0,02→0,28) avec
// freinage +6 % (sin, t 0,26→0,37), « guérison » de l'état spectacle vers l'état net (t 0,10→0,28),
// décalage de l'icône (t 0,34→0,47), lettres décalées (opacité + 8 px, 0,10 chacune, écart recalculé
// (0,7−0,46)/n), ligne de signature en fondu d'ensemble (t 0,72→0,84).
// Adaptations : état spectacle = damier 8×8 en contour bleu lumineux, état net = marque 2×2 ;
// la pose (fin du resserrement) tombe sur le temps 80 ; tenue ≥ 1 s ensuite (R1).
import React from 'react';
import { AbsoluteFill } from 'remotion';
import { E, lerp, seg } from '../lib/Motion';
import { useShotFrame } from '../lib/Shot';
import { beatF, SHOTS } from '../timeline';
import { C, FONT, MONO } from '../theme';
import type { Texts } from '../texts';
import { Mark } from './Mark';

const DUR = 132;
export const S9_START = beatF(80) - SHOTS.s9Fin.from - Math.round(0.28 * (DUR - 1));
const ICON = 120; // 30 × 4
const WORD = 'Chess DB';
const TEXT_W = 560; // largeur estimée du mot (Inter 720, 128 px)
const GAP = 48;
const TOTAL_W = ICON + GAP + TEXT_W;
const SHIFT = -(TOTAL_W / 2 - ICON / 2); // l'ensemble icône + mot finit centré

export const S9Fin: React.FC<{ t: Texts }> = ({ t: tx }) => {
  const f = useShotFrame();
  const t = Math.min(1, Math.max(0, (f - S9_START) / (DUR - 1)));
  const k = seg(t, 0.02, 0.28, E.inOutCubic);
  const brake = Math.sin(seg(t, 0.26, 0.37) * Math.PI) * 0.06;
  const s = lerp(k, 5.4, 1) * (1 + brake);
  const shift = seg(t, 0.34, 0.47, E.inOutCubic) * SHIFT;
  const heal = seg(t, 0.1, 0.28, E.inOutQuad);
  const n = [...WORD].length;
  const st = (0.7 - 0.46) / n;
  const tag = seg(t, 0.72, 0.84, E.outQuad);
  return (
    <AbsoluteFill style={{ background: `radial-gradient(ellipse 820px 460px at 50% 48%, rgba(106,165,230,${0.05 + 0.1 * heal}), transparent 70%), linear-gradient(180deg, #121315, #0a0b0d)`, overflow: 'hidden', fontFamily: FONT }}>
      <div style={{ position: 'absolute', left: 960 - ICON / 2, top: 540 - ICON / 2 - 30, width: ICON, height: ICON, transform: `translateX(${shift}px) scale(${s})` }}>
        {/* État spectacle : damier 8×8 en contour, halo bleu, qui s'efface en se resserrant */}
        <svg viewBox="0 0 30 30" style={{ position: 'absolute', inset: 0, width: '100%', height: '100%', overflow: 'visible', opacity: 1 - heal }}>
          <g style={{ filter: 'blur(0.6px)' }} opacity={0.8}>
            {Array.from({ length: 64 }).map((_, i) => {
              const x = i % 8, y = Math.floor(i / 8);
              return (x + y) % 2 === 0 ? <rect key={i} x={x * 3.75} y={y * 3.75} width={3.75} height={3.75} fill="rgba(106,165,230,0.22)" /> : null;
            })}
          </g>
          <rect x={0} y={0} width={30} height={30} fill="none" stroke="rgba(106,165,230,0.65)" strokeWidth={1.2} style={{ filter: 'blur(1.2px)' }} />
          <rect x={0} y={0} width={30} height={30} fill="none" stroke="#dbe9fb" strokeWidth={0.5} />
          {[1, 2, 3, 4, 5, 6, 7].map((i) => (
            <g key={i} stroke="rgba(219,233,251,0.5)" strokeWidth={0.18}>
              <line x1={i * 3.75} y1={0} x2={i * 3.75} y2={30} />
              <line x1={0} y1={i * 3.75} x2={30} y2={i * 3.75} />
            </g>
          ))}
        </svg>
        {/* État net : la marque 2×2 */}
        <div style={{ position: 'absolute', inset: 0, opacity: heal }}>
          <Mark size={ICON} />
        </div>
      </div>
      <div style={{ position: 'absolute', left: 960 + SHIFT + ICON / 2 + GAP, top: 540 - 30 - 70, height: 140, display: 'flex', alignItems: 'center' }}>
        {[...WORD].map((ch, i) => {
          const lk = seg(t, 0.46 + i * st, 0.46 + i * st + 0.1, E.outCubic);
          return (
            <span key={i} style={{ color: i >= 6 ? C.accent : C.text, fontSize: 128, fontWeight: 720, letterSpacing: '-0.035em', lineHeight: 1, opacity: lk, transform: `translateX(${lerp(lk, 32, 0)}px)`, whiteSpace: 'pre', display: 'inline-block' }}>
              {ch}
            </span>
          );
        })}
      </div>
      <div style={{ position: 'absolute', left: 0, right: 0, top: 540 + 100, textAlign: 'center', fontFamily: MONO, fontSize: 34, letterSpacing: '0.1em', color: C.text2, opacity: tag }}>
        {tx.s9Line}
      </div>
    </AbsoluteFill>
  );
};
