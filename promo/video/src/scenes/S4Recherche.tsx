// Plan 4 — Recherche (type-and-filter, demos/interaction/type-and-filter/TypeAndFilter.tsx).
// Repris : frappe 3 images/caractère, curseur fixe pendant la frappe puis clignotant (cycle 8),
// souffle de 11 images avant le filtre, sorties décalées de 0,4 image (5 images, inOut quad, −8 px),
// glissement vers la vraie place 10 images bezier(0.35,0,0.2,1) avec flottement sin, clic à deux
// cercles (départs décalés de 3, 10 images chacun, rayons 14→54/78), contour 3 px + halo, poussée
// caméra 16 images vers zoom 2,2. Adaptation : des lignes de liste au lieu de cartes ; toutes les
// lignes retenues glissent vers leur vraie place dans la liste filtrée (Q9), puis fondu de 6 images
// vers la capture réelle de l'état filtré (bandeau « Joueur : Carlsen, Magnus · 7 857 parties »).
import React from 'react';
import { AbsoluteFill, Easing, Img, interpolate, staticFile } from 'remotion';
import { BlurLine } from '../lib/BlurLine';
import { useShotFrame } from '../lib/Shot';
import { C, FONT, MONO } from '../theme';
import type { Texts } from '../texts';
import before from '../liste-elo-layout.json';
import after from '../recherche-apres-layout.json';

type Row = { x: number; y: number; w: number; h: number; text: string };
const A = before['[role=row]'] as Row[];
const B = after['[role=row]'] as Row[];
const bY = new Map(B.map((r) => [r.text, r.y]));
const DATA = A.filter((r) => r.y > 140);
const HEADER_SHIFT = 133.4 - 96.6;

export const QUERY = 'Carlsen, Magnus';
export const TYPE_START = 8;
export const TYPE_END = TYPE_START + QUERY.length * 3;
export const FILTER_START = TYPE_END + 11;
const SLIDE = 10;
const SWAP = FILTER_START + 14; // fondu vers la capture filtrée
export const CLICK = SWAP + 18;
export const PUSH_START = CLICK + 6;
export const TARGET_AFTER = B.find((r) => r.text.includes('playoff2'))!;
const TARGET_BEFORE = A.find((r) => r.text === TARGET_AFTER.text)!;
export const CLICK_PT = { x: 300, y: TARGET_AFTER.y + TARGET_AFTER.h / 2 };
const SEARCH = { x: 672, y: 34, w: 318, h: 25 }; // champ de recherche (px CSS de la capture)

type Cam = { cx: number; cy: number; zoom: number };
// Frappe : caméra sur le champ (texte tapé ≈ 35 px à l'écran), puis recul sur la liste pendant le souffle.
const CAM_TYPE: Cam = { cx: 830, cy: 208, zoom: 2.6 };
const CAM0: Cam = { cx: 622, cy: 349, zoom: 1.55 };
export const CAM_END: Cam = { cx: CLICK_PT.x + 260, cy: CLICK_PT.y, zoom: 2.2 };
const mix = (a: Cam, b: Cam, p: number): Cam => ({ cx: a.cx + (b.cx - a.cx) * p, cy: a.cy + (b.cy - a.cy) * p, zoom: a.zoom + (b.zoom - a.zoom) * p });
const camE = Easing.bezier(0.33, 0, 0.15, 1);
export const camAt = (f: number): Cam => {
  const back = interpolate(f, [TYPE_END + 1, FILTER_START - 1], [0, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: camE });
  const p = interpolate(f, [PUSH_START, PUSH_START + 16], [0, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: camE });
  return mix(mix(CAM_TYPE, CAM0, back), CAM_END, p);
};
export const camStyle = (c: Cam): React.CSSProperties => ({
  position: 'absolute', width: 1920, height: 1080, transformOrigin: '0 0',
  transform: `translate(${960 - c.cx * c.zoom}px, ${540 - c.cy * c.zoom}px) scale(${c.zoom})`,
});

const Crop: React.FC<{ src: string; y: number; h: number; dy?: number; opacity?: number; extra?: React.CSSProperties }> = ({ src, y, h, dy = 0, opacity = 1, extra }) => (
  <div style={{ position: 'absolute', left: 0, top: y, width: 1572, height: h, overflow: 'hidden', transform: `translateY(${dy}px)`, opacity, ...extra }}>
    <Img src={staticFile(src)} style={{ position: 'absolute', left: 0, top: -y, width: 1920, height: 1080 }} />
  </div>
);

export const S4Recherche: React.FC<{ t: Texts }> = ({ t }) => {
  const count = t.s4Count;
  const f = useShotFrame();
  const cam = camAt(f);
  const typed = f < TYPE_START ? 0 : Math.min(QUERY.length, Math.floor((f - TYPE_START) / 3) + 1);
  const caretOn = f >= TYPE_START - 2 && f <= CLICK && (f <= TYPE_END + 2 || Math.floor((f - TYPE_END - 2) / 8) % 2 === 0);
  const filtering = f >= FILTER_START;
  const slideT = interpolate(f, [FILTER_START, FILTER_START + SLIDE], [0, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: Easing.bezier(0.35, 0, 0.2, 1) });
  const swap = interpolate(f, [SWAP, SWAP + 6], [0, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' });
  const float = Math.sin(slideT * Math.PI);
  let rank = 0;
  return (
    <AbsoluteFill style={{ background: C.bgApp, overflow: 'hidden', fontFamily: FONT }}>
      <div style={camStyle(cam)}>
        <Img src={staticFile('textures/liste-elo-2x.png')} style={{ position: 'absolute', width: 1920, height: 1080 }} />
        {filtering && swap < 1 && (
          <>
            <div style={{ position: 'absolute', left: 0, top: 96, width: 1572, height: 944, background: C.bgSurface }} />
            <Crop src="textures/liste-elo-2x.png" y={96.6} h={52.8} dy={HEADER_SHIFT * slideT} />
            {DATA.map((r) => {
              const to = bY.get(r.text);
              if (to === undefined) {
                const cue = FILTER_START + rank++ * 0.4;
                const o = interpolate(f, [cue, cue + 5], [0, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: Easing.inOut(Easing.quad) });
                return o >= 1 ? null : <Crop key={r.y} src="textures/liste-elo-2x.png" y={r.y} h={r.h} dy={8 * o} opacity={1 - o} />;
              }
              const isTarget = r.text === TARGET_BEFORE.text;
              return (
                <Crop key={r.y} src="textures/liste-elo-2x.png" y={r.y} h={r.h} dy={(to - r.y) * slideT}
                  extra={isTarget ? { zIndex: 2, transform: `translateY(${(to - r.y) * slideT}px) scale(${1 + 0.02 * float})`, boxShadow: `0 ${2 + 14 * float}px ${6 + 26 * float}px rgba(0,0,0,${0.3 + 0.3 * float})` } : undefined} />
              );
            })}
          </>
        )}
        {swap > 0 && <Img src={staticFile(f >= CLICK ? 'textures/recherche-clic-2x.png' : 'textures/recherche-apres-2x.png')} style={{ position: 'absolute', width: 1920, height: 1080, opacity: swap }} />}
        {/* Champ de recherche : pièce de fond sur le texte indicatif, texte tapé + curseur (avant le fondu) */}
        {swap < 1 && (
          <div style={{ opacity: 1 - swap }}>
            <div style={{ position: 'absolute', left: SEARCH.x + 26, top: SEARCH.y + 3, width: SEARCH.w - 30, height: SEARCH.h - 6, background: C.bgInput }} />
            <div style={{ position: 'absolute', left: SEARCH.x + 30, top: SEARCH.y, height: SEARCH.h, display: 'flex', alignItems: 'center', fontSize: 13.5, color: C.text, whiteSpace: 'pre' }}>
              <span>{QUERY.slice(0, typed)}</span>
              {caretOn && <span style={{ display: 'inline-block', width: 1.2, height: 15, marginLeft: 1, background: C.accent }} />}
            </div>
          </div>
        )}
        {[0, 1].map((k) => {
          const st = CLICK + k * 3;
          if (f < st || f > st + 10) return null;
          const p = interpolate(f, [st, st + 10], [0, 1], { easing: Easing.out(Easing.cubic) });
          const rad = (14 + ((k === 0 ? 54 : 78) - 14) * p) / 2.2;
          return <div key={k} style={{ position: 'absolute', left: CLICK_PT.x - rad, top: CLICK_PT.y - rad, width: rad * 2, height: rad * 2, borderRadius: '50%', border: `1px solid ${C.accent}`, opacity: 1 - p, zIndex: 5 }} />;
        })}
        {f >= CLICK + 2 && (
          <div style={{
            position: 'absolute', left: -2, top: TARGET_AFTER.y - 2, width: 1574, height: TARGET_AFTER.h + 4, borderRadius: 4,
            border: `1.5px solid ${C.accent}`, boxShadow: '0 0 18px rgba(106,165,230,0.5)', zIndex: 4,
            opacity: interpolate(f, [CLICK + 2, CLICK + 5], [0.5, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' }),
          }} />
        )}
      </div>
      <AbsoluteFill style={{ background: 'linear-gradient(0deg, rgba(13,14,16,0.96) 0%, rgba(13,14,16,0.9) 34%, rgba(13,14,16,0) 60%)', opacity: interpolate(f, [PUSH_START + 20, PUSH_START + 28], [1, 0], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' }) }}>
        <div style={{ position: 'absolute', left: 120, bottom: 100 }}>
          <BlurLine text={t.s4Label} frame={f} start={2} gap={0.04} dyRatio={0.8} fontSize={34} style={{ fontFamily: MONO, color: C.accent, letterSpacing: '0.12em', textTransform: 'uppercase', marginBottom: 20 }} />
          <BlurLine text={t.s4Title} frame={f} start={8} fontSize={84} style={{ fontWeight: 700, color: C.text, letterSpacing: '-0.03em', lineHeight: 1.05 }} />
          <div style={{ marginTop: 22, height: 44 }}>
            <BlurLine text={count} frame={f} start={FILTER_START} span={30} gap={0.08} dyRatio={0.6} fontSize={40} style={{ fontFamily: MONO, color: C.text2, letterSpacing: '0.02em' }} />
          </div>
        </div>
      </AbsoluteFill>
    </AbsoluteFill>
  );
};
