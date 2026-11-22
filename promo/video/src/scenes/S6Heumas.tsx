// Plan 6 — Heumas (spotlight-hero-card, demos/opening/spotlight-hero-card/SpotlightHeroCard.tsx).
// Repris : 4 stations du faisceau puis verrouillage (bassin 620→420→360, pulsation +6 %, vignette
// 0,16→0,34→0,42), poussée 16 images bezier(0.35,0,0.2,1) vers une vue de côté gauche (rotY dominant),
// montée 10 images bezier(0.2,1.25,0.3,1), balancement sin 4 px / 40 images, deux tours de lumière
// (14 images vif, 20 images plus doux), anneau qui s'éteint, repose 18 images bezier(0.4,0,0.3,1.05)
// avec pression 0,997, ombre double qui grandit avec la hauteur, pièce d'emplacement + contour,
// annotation 3D à gauche dans le même espace (C3), surlignage du mot clé.
// Adaptations : héros = l'échiquier de la vraie fenêtre Partie ; survol allongé (≈ 98 images) pour
// montrer Heumas : curseur → pièce tenue (vraie capture : cases colorées) → la dame glisse en d3
// (19.♕xd3, le coup de la partie) ; repose sur le temps 58. Thème sombre : bassin froid, accent bleu.
import React from 'react';
import { AbsoluteFill, Easing, Img, interpolate, staticFile } from 'remotion';
import { CamKey, PageCam } from '../lib/PageCam';
import { useShotFrame } from '../lib/Shot';
import { beatF, SHOTS } from '../timeline';
import { C, FONT, MONO } from '../theme';
import type { Texts } from '../texts';

const B = { x: 588, y: 134.8, s: 704 };
const SQ = B.s / 8;
const sqPos = (file: number, rank: number) => ({ x: B.x + file * SQ, y: B.y + (8 - rank) * SQ });
const D1 = sqPos(3, 1), D3 = sqPos(3, 3);
const MCX = B.x + B.s / 2, MCY = B.y + B.s / 2;

// Repères (images du plan)
export const LOCK = 32, PUSH_END = 48, RISE_END = 58;
export const RESEAT_END = beatF(58) - SHOTS.s6Heumas.from; // pose sur le temps 58
const RESEAT_START = RESEAT_END - 18;
export const BEAM1: [number, number] = [60, 74], BEAM2: [number, number] = [80, 100];
export const CUR_IN = 76, PRESS = 92, COLORS: [number, number] = [96, 104];
export const DRAG: [number, number] = [142, 154];
const AFTER = DRAG[1];

const CAM: CamKey[] = [
  { frame: 0, cx: 960, cy: 540, zoom: 1, rotX: 0, rotY: 0, rotZ: 0, persp: 1200 },
  { frame: LOCK, cx: 960, cy: 540, zoom: 1, rotX: 0, rotY: 0, rotZ: 0, persp: 1200 },
  { frame: PUSH_END, cx: MCX - 330, cy: MCY, zoom: 1.2, rotX: 5, rotY: 20, rotZ: 1.2, persp: 1200 },
  { frame: 400, cx: MCX - 330, cy: MCY, zoom: 1.2, rotX: 5, rotY: 20, rotZ: 1.2, persp: 1200 },
];
const POP = Easing.bezier(0.2, 1.25, 0.3, 1);
const RESEAT = Easing.bezier(0.4, 0, 0.3, 1.05);
const cl = { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' } as const;

const Cursor: React.FC<{ x: number; y: number; down: number; opacity: number }> = ({ x, y, down, opacity }) => (
  <svg width={22} height={30} viewBox="0 0 22 30" style={{ position: 'absolute', left: x - 2, top: y - 1, opacity, transform: `translateZ(4px) scale(${1 - 0.12 * down})`, transformOrigin: '2px 1px', filter: 'drop-shadow(0 3px 4px rgba(0,0,0,0.6))' }}>
    <path d="M2 1 L2 24 L8 18.5 L12.5 28 L16 26.4 L11.6 17.2 L19.5 17.2 Z" fill="#fff" stroke="#111" strokeWidth={1.4} strokeLinejoin="round" />
  </svg>
);

export const S6Heumas: React.FC<{ t: Texts }> = ({ t }) => {
  const f = useShotFrame();
  const spotE = Easing.bezier(0.4, 0, 0.3, 1);
  // Stations en % de l'écran ; la dernière vise le centre de l'échiquier (49 %, 45 %) puis suit la poussée
  const spotX = interpolate(f, [4, 8, 16, 22, 28, PUSH_END], [18, 18, 82, 30, 49, 42], { ...cl, easing: spotE });
  const spotY = interpolate(f, [4, 8, 16, 22, 28, PUSH_END], [30, 30, 40, 70, 45, 50], { ...cl, easing: spotE });
  const spotOn = interpolate(f, [2, 10], [0, 1], cl) * interpolate(f, [RESEAT_END + 6, RESEAT_END + 26], [1, 0.55], cl);
  const pool = interpolate(f, [22, LOCK, PUSH_END], [620, 420, 520], { ...cl, easing: spotE }) * (1 + interpolate(f, [LOCK, LOCK + 4, LOCK + 9], [0, 0.06, 0], cl));
  const vignette = interpolate(f, [22, LOCK, PUSH_END], [0.16, 0.34, 0.42], cl);

  const rise = interpolate(f, [PUSH_END, RISE_END], [0, 1], { ...cl, easing: POP });
  const reseat = interpolate(f, [RESEAT_START, RESEAT_END], [0, 1], { ...cl, easing: RESEAT });
  const lift = rise * (1 - reseat);
  const z = 110 * lift + Math.sin(((f - RISE_END) / 40) * Math.PI * 2) * 4 * lift;
  const press = interpolate(f, [RESEAT_END - 4, RESEAT_END - 1, RESEAT_END], [1, 0.997, 1], cl);
  const landed = f >= RESEAT_END;
  const shadow = `0 ${8 * lift}px ${10 + 12 * lift}px rgba(0,0,0,${0.35 * lift}), 0 ${46 * lift}px ${90 * lift}px rgba(0,0,0,${0.5 * lift})`;
  const slotVis = Math.min(1, rise * 2) * (1 - reseat);
  const landPulse = interpolate(f, [RESEAT_END - 4, RESEAT_END, RESEAT_END + 4], [0, 1, 0], cl);
  const slotEdge = Math.min(1, 0.4 * (1 - reseat)) + landPulse * 0.6;
  const b1 = interpolate(f, BEAM1, [0, 1], cl), b1On = f >= BEAM1[0] - 1 && f <= BEAM1[1] + 1;
  const b2 = interpolate(f, BEAM2, [0, 1], { ...cl, easing: Easing.bezier(0.4, 0, 0.4, 1) }), b2On = f >= BEAM2[0] - 1 && f <= BEAM2[1] + 1;
  const trail = interpolate(f, [BEAM2[1], BEAM2[1] + 12], [0.35, 0], cl);
  const hires = interpolate(f, [LOCK, LOCK + 6], [0, 1], cl);

  // Heumas : couleurs (vraie capture pièce tenue), puis glissé de la dame d1→d3
  const colors = interpolate(f, COLORS, [0, 1], cl) * (f < AFTER ? 1 : 0);
  const drag = interpolate(f, DRAG, [0, 1], { ...cl, easing: Easing.bezier(0.3, 0, 0.2, 1) });
  const after = f >= AFTER ? 1 : 0;
  const curIn = interpolate(f, [CUR_IN, CUR_IN + 14], [0, 1], { ...cl, easing: Easing.bezier(0.3, 0, 0.2, 1) });
  const start = { x: B.x + B.s + 60, y: B.y + 5.6 * SQ };
  const grip = { x: D1.x + SQ * 0.55, y: D1.y + SQ * 0.55 };
  const curX = f < DRAG[0] ? start.x + (grip.x - start.x) * curIn : grip.x + (D3.x - D1.x) * drag;
  const curY = f < DRAG[0] ? start.y + (grip.y - start.y) * curIn : grip.y + (D3.y - D1.y) * drag;
  const down = interpolate(f, [PRESS, PRESS + 3], [0, 1], cl) * (1 - interpolate(f, [DRAG[1], DRAG[1] + 3], [0, 1], cl));
  const curVis = interpolate(f, [CUR_IN, CUR_IN + 4], [0, 1], cl) * interpolate(f, [DRAG[1] + 4, DRAG[1] + 12], [1, 0], cl);

  // Annotation 3D (même espace que l'échiquier)
  const noteIn = interpolate(f, [62, 74], [0, 1], { ...cl, easing: Easing.bezier(0.2, 0.75, 0.3, 1) });
  const noteOut = interpolate(f, [RESEAT_START - 2, RESEAT_START + 8], [1, 0], cl);
  const noteVis = noteIn * noteOut;
  const noteZ = 92 + Math.sin(((f - 62) / 44) * Math.PI * 2) * 3;
  const hl = interpolate(f, [78, 90], [0, 1], { ...cl, easing: Easing.bezier(0.3, 0, 0.2, 1) });
  const subIn = interpolate(f, [COLORS[0], COLORS[1] + 6], [0, 1], cl);

  const bw = B.s + 6, bh = B.s + 6;
  const boardImg = after ? 'textures/echiquier-apres-4x.png' : 'textures/echiquier-4x.png';
  return (
    <AbsoluteFill style={{ background: C.bgApp, fontFamily: FONT }}>
      <PageCam src="textures/partie-2x.png" pageH={1080} keys={CAM} frame={f} ease={Easing.bezier(0.35, 0, 0.2, 1)} bg={C.bgDeep}>
        <div style={{ transformStyle: 'preserve-3d' }}>
          {slotVis > 0.02 && (
            <div style={{ position: 'absolute', left: B.x - 2, top: B.y - 2, width: B.s + 4, height: B.s + 4, background: '#121315', borderRadius: 4, boxShadow: `inset 0 0 40px rgba(106,165,230,${0.14 * slotEdge})`, opacity: slotVis }}>
              <div style={{ position: 'absolute', inset: 0, borderRadius: 4, border: `1.5px solid ${C.accent}`, opacity: slotEdge }} />
            </div>
          )}
          <div style={{ position: 'absolute', left: B.x, top: B.y, width: B.s, height: B.s, transform: `translateZ(${z}px) scale(${press})`, transformOrigin: 'center center', transformStyle: 'preserve-3d' }}>
            <div style={{ position: 'absolute', inset: 0, overflow: 'hidden', boxShadow: landed ? 'none' : shadow }}>
              <div style={{ position: 'absolute', inset: 0, overflow: 'hidden' }}>
                <Img src={staticFile('textures/partie-2x.png')} style={{ position: 'absolute', left: -B.x, top: -B.y, width: 1920, height: 1080 }} />
              </div>
              <Img src={staticFile(boardImg)} style={{ position: 'absolute', inset: 0, width: '100%', height: '100%', opacity: after ? 1 : hires }} />
              {colors > 0 && <Img src={staticFile('textures/echiquier-tenue-4x.png')} style={{ position: 'absolute', inset: 0, width: '100%', height: '100%', opacity: colors }} />}
              {/* Glissé : la case d1 se vide (couleur de la case tenue), la dame suit le curseur */}
              {f >= DRAG[0] && f < AFTER && (
                <>
                  <div style={{ position: 'absolute', left: D1.x - B.x, top: D1.y - B.y, width: SQ, height: SQ, overflow: 'hidden' }}>
                    <Img src={staticFile('textures/echiquier-apres-4x.png')} style={{ position: 'absolute', left: -(D1.x - B.x), top: -(D1.y - B.y), width: B.s, height: B.s }} />
                  </div>
                  <Img src={staticFile('textures/dame-blanche-4x.png')} style={{ position: 'absolute', left: D1.x - B.x + 0.75 + (D3.x - D1.x) * drag, top: D1.y - B.y + 0.75 + (D3.y - D1.y) * drag - 6 * Math.sin(drag * Math.PI), width: SQ - 1.5, height: SQ - 1.5, filter: 'drop-shadow(0 6px 6px rgba(0,0,0,0.45))' }} />
                </>
              )}
              <div style={{ position: 'absolute', inset: 0, background: 'linear-gradient(160deg, rgba(255,255,255,0.16), transparent 40%)', opacity: lift }} />
            </div>
            <div style={{ position: 'absolute', inset: 0, boxShadow: `inset 0 0 0 1px rgba(255,255,255,${0.5 * lift})` }} />
            {(b1On || b2On) && lift > 0.4 && (
              <svg width={bw} height={bh} viewBox={`0 0 ${bw} ${bh}`} style={{ position: 'absolute', left: -3, top: -3, overflow: 'visible', opacity: b1On ? 1 : 0.62, filter: `drop-shadow(0 0 6px ${C.accent}) drop-shadow(0 0 18px rgba(200,225,255,0.55))` }}>
                {[{ c: C.accent, w: b1On ? 5 : 3.5 }, { c: 'rgba(235,245,255,0.98)', w: b1On ? 2.5 : 1.75 }].map((s, i) => (
                  <rect key={i} x={2} y={2} width={bw - 4} height={bh - 4} rx={6} fill="none" stroke={s.c} strokeWidth={s.w} strokeLinecap="round" pathLength={1} strokeDasharray="0.14 1" strokeDashoffset={-(b1On ? b1 : b2)} />
                ))}
              </svg>
            )}
            {trail > 0.01 && <div style={{ position: 'absolute', inset: -3, borderRadius: 9, border: `1.5px solid ${C.accent}`, opacity: trail }} />}
            {curVis > 0 && <Cursor x={curX - B.x} y={curY - B.y} down={down} opacity={curVis} />}
          </div>
          {noteVis > 0 && (
            <div style={{ transformStyle: 'preserve-3d' }}>
              <div style={{ position: 'absolute', left: -60, top: 230, width: 680, height: 420, transform: 'translateZ(1px)', background: 'radial-gradient(ellipse at 50% 50%, rgba(13,14,16,0.92) 30%, rgba(13,14,16,0.7) 55%, transparent 75%)', opacity: noteVis }} />
              <div style={{ position: 'absolute', left: 70, top: 470, width: 420, height: 110, transform: 'translateZ(2px)', background: 'radial-gradient(ellipse at 50% 50%, rgba(0,0,0,0.6), transparent 70%)', filter: 'blur(14px)', opacity: 0.6 * noteVis }} />
              <div style={{ position: 'absolute', left: 40, top: 300, width: 520, transform: `translateZ(${noteZ}px) translateY(${(1 - noteIn) * 26}px)`, opacity: noteVis, filter: noteIn < 1 ? `blur(${(1 - noteIn) * 4}px)` : undefined }}>
                <div style={{ fontFamily: MONO, fontSize: 25, letterSpacing: '0.1em', textTransform: 'uppercase', color: C.accent, marginBottom: 16 }}>{t.s6Label}</div>
                <div style={{ position: 'relative', display: 'inline-block' }}>
                  <div style={{ position: 'absolute', left: -6, top: '14%', bottom: '2%', width: `calc(${hl} * (100% + 12px))`, background: 'rgba(106,165,230,0.24)', borderRadius: 5 }} />
                  <div style={{ position: 'relative', fontSize: 64, fontWeight: 700, color: C.text, lineHeight: 1.08, letterSpacing: '-0.025em' }}>{t.s6Title}</div>
                </div>
                <div style={{ marginTop: 18, fontSize: 29, fontWeight: 450, lineHeight: 1.3, color: C.text2, opacity: subIn, transform: `translateY(${(1 - subIn) * 10}px)` }}>{t.s6Sub}</div>
              </div>
            </div>
          )}
        </div>
      </PageCam>
      <AbsoluteFill style={{ background: `radial-gradient(${pool}px ${pool * 0.8}px at ${spotX}% ${spotY}%, rgba(215,230,255,0.12), rgba(215,230,255,0.03) 45%, rgba(0,0,0,${vignette * spotOn}) 100%)`, opacity: spotOn }} />
    </AbsoluteFill>
  );
};
