// Plan 3 — Import (bezier-source-converge-merge, demos/ui-entrance/bezier-source-converge-merge/).
// Géométrie, courbes, progrès (conv 0,34→0,74 inOutCubic, rétrécissement 44→15→0 avec pivot à 0,75,
// paquets sur 2 cycles entiers, effacement 0,78→0,9, pulsation du badge outBack +12 %) repris de la démo
// en coordonnées de conception 440×240, agrandies ×3 (zoom CSS pour des textes nets).
// Adaptations : fond sombre aux couleurs du logiciel ; nœuds en pastilles de texte (pas de logos) ;
// badge = marque Chess DB ; l'animation de 168 images démarre à l'image 50 du plan pour que
// l'absorption (conv = 1, t = 0,74) tombe sur le temps 32, entrée de la pleine puissance musicale.
import React from 'react';
import { AbsoluteFill, Img, staticFile } from 'remotion';
import { BlurLine } from '../lib/BlurLine';
import { E, lerp, seg } from '../lib/Motion';
import { useShotFrame } from '../lib/Shot';
import { beatF, SHOTS } from '../timeline';
import { C, FONT, MONO } from '../theme';
import type { Texts } from '../texts';
import { Mark } from './Mark';

const DUR = 168;
const ABSORB_T = 0.74;
// Pause ajoutée avant la convergence (t figé à 0,30) : les sources restent lisibles, immobiles.
export const S3_HOLD = 44;
export const S3_ANIM_START = beatF(32) - SHOTS.s3Import.from - Math.round(ABSORB_T * DUR) - S3_HOLD;
const PRE_T = 0.3;

const K = 3; // agrandissement du canevas de conception
const XC = 332, YC = 120;
const YS = [36, 92, 148, 204];
const clamp01 = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v);
type Pt = { x: number; y: number };
const cubic = (y0: number, u: number): Pt => {
  const v = 1 - u;
  return {
    x: v * v * v * 74 + 3 * v * v * u * 186 + 3 * v * u * u * 214 + u * u * u * XC,
    y: v * v * v * y0 + 3 * v * v * u * y0 + 3 * v * u * u * YC + u * u * u * YC,
  };
};
const SAMPLES = 1600, LINE_LEN = 96;
const mkPathGeom = (y0: number) => {
  const cum: number[] = [0];
  let px = 74, py = y0, acc = 0;
  for (let k = 1; k <= SAMPLES; k++) {
    const p = cubic(y0, k / SAMPLES);
    acc += Math.hypot(p.x - px, p.y - py);
    cum.push(acc);
    px = p.x; py = p.y;
  }
  const len = LINE_LEN + acc;
  const pointAt = (s: number): Pt => {
    const sc = Math.max(0, Math.min(len, s));
    if (sc <= LINE_LEN) return { x: -22 + sc, y: y0 };
    const target = sc - LINE_LEN;
    let lo = 0, hi = SAMPLES;
    while (lo < hi) { const mid = (lo + hi) >> 1; if (cum[mid] < target) lo = mid + 1; else hi = mid; }
    const i = Math.max(1, lo);
    const s0 = cum[i - 1], s1 = cum[i];
    return cubic(y0, (i - 1 + (s1 > s0 ? (target - s0) / (s1 - s0) : 0)) / SAMPLES);
  };
  let f0 = 0.2;
  for (let k = 1; k <= 400; k++) { const q = k / 400; if (pointAt(len * q).x >= 74) { f0 = q; break; } }
  return { len, pointAt, f0 };
};
const GEOMS = YS.map(mkPathGeom);

export const S3Import: React.FC<{ t: Texts }> = ({ t: tx }) => {
  const f = useShotFrame();
  const a = f - S3_ANIM_START;
  const aT = a < PRE_T * (DUR - 1) ? a : a < PRE_T * (DUR - 1) + S3_HOLD ? PRE_T * (DUR - 1) : a - S3_HOLD;
  const t = Math.min(1, Math.max(0, aT / (DUR - 1)));
  const conv = seg(t, 0.34, 0.74, E.inOutCubic);
  const erase = seg(t, 0.78, 0.9, E.outQuad);
  // paquets : 3 cycles entiers sur toute la durée de transport (pause comprise)
  const pkCycle = (Math.min(1, Math.max(0, (a - 0.1 * (DUR - 1)) / (0.64 * (DUR - 1) + S3_HOLD))) * 3) % 1;
  const pkT = Math.min(1, Math.max(0, aT / (DUR - 1)));
  const bp = seg(t, 0.16, 0.26, E.outCubic);
  const badgeScale = lerp(bp, 0.7, 1) * (1 + seg(t, 0.7, 0.78, E.outBack) * 0.12 - seg(t, 0.78, 0.86, E.outQuad) * 0.12);
  const capShow = seg(t, 0.76, 0.86, E.outCubic);

  return (
    <AbsoluteFill style={{ background: C.bgDeep, overflow: 'hidden', fontFamily: FONT }}>
      <Img src={staticFile('textures/import-2x.png')} style={{ position: 'absolute', inset: -40, width: 2000, height: 1160, filter: 'blur(22px) brightness(0.3) saturate(0.7)' }} />
      <AbsoluteFill style={{ background: 'radial-gradient(ellipse 900px 600px at 62% 58%, rgba(106,165,230,0.10), transparent 70%)' }} />

      <div style={{ position: 'absolute', left: 120, top: 96 }}>
        <BlurLine text={tx.s3Label} frame={f} start={4} gap={0.04} dyRatio={0.8} fontSize={34} style={{ fontFamily: MONO, color: C.accent, letterSpacing: '0.12em', textTransform: 'uppercase', marginBottom: 20 }} />
        <BlurLine text={tx.s3Title} frame={f} start={10} fontSize={76} style={{ fontWeight: 700, color: C.text, letterSpacing: '-0.03em', lineHeight: 1.05, maxWidth: 1600 }} />
        <div style={{ marginTop: 18 }}><BlurLine text={tx.s3Sub} frame={f} start={30} gap={0.04} dyRatio={0.6} fontSize={40} style={{ fontWeight: 450, color: C.text2 }} /></div>
      </div>

      {/* Canevas 440×240 de la démo, agrandi par zoom CSS */}
      <div style={{ position: 'absolute', left: 960 - 220 * K + 60, top: 640 - 120 * K + 40 }}>
      <div style={{ position: 'relative', width: 440, height: 240, zoom: K }}>
        <svg width={440} height={240} viewBox="0 0 440 240" style={{ position: 'absolute', left: 0, top: 0, overflow: 'visible' }}>
          {YS.map((y, i) => {
            const { len } = GEOMS[i];
            const draw = seg(t, 0.04 + i * 0.045, 0.04 + i * 0.045 + 0.17, E.outQuad);
            const off = erase > 0 ? -erase * len : len * (1 - draw);
            return (
              <path key={i} d={`M -22,${y} L 74,${y} C 186,${y} 214,${YC} ${XC},${YC}`} fill="none" stroke={C.text2} strokeWidth={0.9}
                strokeDasharray={len} strokeDashoffset={off.toFixed(2)} opacity={(draw * 0.7 * (1 - clamp01((erase - 0.85) / 0.15))).toFixed(3)} />
            );
          })}
        </svg>
        {YS.map((_, i) => {
          const { len, pointAt, f0 } = GEOMS[i];
          const tt = conv;
          const pt = pointAt(len * (f0 + (1 - f0) * tt));
          const size = tt < 0.75 ? lerp(tt / 0.75, 44, 15) : lerp((tt - 0.75) / 0.25, 15, 0);
          const appear = seg(t, 0.02 + i * 0.04, 0.02 + i * 0.04 + 0.1, E.outCubic);
          const label = tx.s3Sources[i];
          const w = size * (0.9 + label.length * 0.2); // pastille : largeur selon le texte, même courbe de taille
          const pf = f0 + (1 - f0) * ((pkCycle + i * 0.13) % 1);
          const q = pointAt(len * pf);
          const pkOn = seg(pkT, 0.1, 0.16) * (1 - seg(pkT, 0.7, 0.76));
          return (
            <React.Fragment key={i}>
              <div style={{
                position: 'absolute', left: 0, top: 0, width: Math.max(0.1, w), height: Math.max(0.1, size), borderRadius: size / 2,
                background: C.bgElevated, border: `0.4px solid ${C.border}`, boxSizing: 'border-box', boxShadow: '0 3px 12px rgba(0,0,0,.45)',
                display: 'flex', alignItems: 'center', justifyContent: 'center', fontWeight: 650, color: C.text, whiteSpace: 'nowrap',
                fontSize: Math.max(2, size * 0.27), letterSpacing: '-0.01em',
                transform: `translate(${(pt.x - w + size / 2).toFixed(2)}px,${(pt.y - size / 2).toFixed(2)}px) scale(${appear.toFixed(3)})`,
                transformOrigin: `${w - size / 2}px ${size / 2}px`,
                opacity: (appear * (tt > 0.92 ? clamp01((1 - tt) / 0.08) : 1)).toFixed(3),
              }}>{label}</div>
              <div style={{
                position: 'absolute', left: 0, top: 0, width: 7, height: 7, borderRadius: '50%', border: `1.5px solid ${C.accent}`, boxSizing: 'border-box',
                background: 'rgba(106,165,230,.18)', transform: `translate(${(q.x - 3.5).toFixed(2)}px,${(q.y - 3.5).toFixed(2)}px)`,
                opacity: (pkOn * (1 - Math.abs(((pkCycle + i * 0.13) % 1) - 0.5) * 0.6)).toFixed(3),
              }} />
            </React.Fragment>
          );
        })}
        <div style={{
          position: 'absolute', width: 40, height: 40, left: XC - 20, top: YC - 20, borderRadius: '50%', background: C.bgElevated,
          border: `0.6px solid ${C.accent}`, boxSizing: 'border-box', boxShadow: '0 0 18px rgba(106,165,230,0.25)',
          display: 'flex', alignItems: 'center', justifyContent: 'center', opacity: bp, transform: `scale(${badgeScale})`,
        }}>
          <Mark size={17} />
        </div>
        <div style={{ position: 'absolute', left: XC - 60, width: 120, top: YC + 28, textAlign: 'center', fontSize: 12, fontWeight: 600, color: C.text, opacity: capShow, transform: `translateY(${(1 - capShow) * 4}px)` }}>
          {tx.s3Badge}
        </div>
      </div>
      </div>
    </AbsoluteFill>
  );
};
