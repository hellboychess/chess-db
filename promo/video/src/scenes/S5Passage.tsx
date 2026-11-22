// Plan 5 — Liste → partie (shot-transitions F « mask-wipe », demos/transition/shot-transitions/MaskWipeReal.tsx).
// La ligne cliquée devient une fenêtre qui s'agrandit jusqu'au plein écran, bezier(0.5,0,0.2,1) ;
// la fenêtre Partie pousse depuis l'intérieur (échelle 0,42→1, même progrès), la face de la ligne
// s'efface en 1−2,2t. Durée : 43 images (temps 43→46) au lieu de 45.
import React from 'react';
import { AbsoluteFill, Easing, Img, interpolate, staticFile } from 'remotion';
import { useShotFrame } from '../lib/Shot';
import { SHOTS } from '../timeline';
import { C } from '../theme';
import { CAM_END, camStyle, TARGET_AFTER } from './S4Recherche';

const DUR = SHOTS.s5Passage.to - SHOTS.s5Passage.from;
const toScreen = (x: number, y: number) => ({ x: 960 + (x - CAM_END.cx) * CAM_END.zoom, y: 540 + (y - CAM_END.cy) * CAM_END.zoom });

export const S5Passage: React.FC = () => {
  const f = useShotFrame();
  const t = interpolate(f, [0, DUR], [0, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: Easing.bezier(0.5, 0, 0.2, 1) });
  const p0 = toScreen(0, TARGET_AFTER.y - 2);
  const p1 = toScreen(1572, TARGET_AFTER.y + TARGET_AFTER.h + 2);
  const g0 = { x: p0.x, y: p0.y, w: p1.x - p0.x, h: p1.y - p0.y, r: 4 * CAM_END.zoom };
  const x = g0.x + (0 - g0.x) * t, y = g0.y + (0 - g0.y) * t;
  const w = g0.w + (1920 - g0.w) * t, h = g0.h + (1080 - g0.h) * t;
  const r = g0.r * (1 - t);
  const inner = 0.42 + 0.58 * t;
  return (
    <AbsoluteFill style={{ background: C.bgApp, overflow: 'hidden' }}>
      <div style={camStyle(CAM_END)}>
        <Img src={staticFile('textures/recherche-clic-2x.png')} style={{ position: 'absolute', width: 1920, height: 1080 }} />
      </div>
      <div style={{ position: 'absolute', left: x, top: y, width: w, height: h, borderRadius: r, overflow: 'hidden', boxShadow: t > 0 && t < 1 ? '0 16px 56px rgba(0,0,0,0.55)' : 'none' }}>
        <div style={{ position: 'absolute', width: 1920, height: 1080, left: '50%', top: '50%', transform: `translate(-50%, -50%) scale(${inner})`, background: C.bgApp }}>
          <Img src={staticFile('textures/partie-2x.png')} style={{ position: 'absolute', width: 1920, height: 1080 }} />
        </div>
        <div style={{ position: 'absolute', inset: 0, overflow: 'hidden', opacity: Math.max(0, 1 - t * 2.2) }}>
          <div style={{ ...camStyle(CAM_END), left: -x, top: -y }}>
            <Img src={staticFile('textures/recherche-clic-2x.png')} style={{ position: 'absolute', width: 1920, height: 1080 }} />
          </div>
        </div>
      </div>
    </AbsoluteFill>
  );
};
