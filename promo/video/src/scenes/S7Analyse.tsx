// Plan 7 — Analyse de partie (chart-live-moves · oscilloscope-stream, demos/data/chart-live-moves/OscilloscopeStreamV2.tsx).
// Repris : vrai contexte de graphique, point d'écriture lumineux (rayon 10,5 + halo 24) avec traîne
// floutée de 160 px, UN seul événement (lecture agrandie ×1,32 et passée à la couleur d'alerte),
// freinage out-cubic sur 12 images, puis immobilité vraie ≥ 36 images.
// Adaptations : la vraie courbe de la partie (capture du logiciel, Q1) s'écrit de gauche à droite comme
// dans le logiciel pendant l'analyse — la tête avance au lieu de faire défiler la page ; l'événement est
// la vraie gaffe 33.♕xa6?? (demi-coup 65), placée sur le temps 66.
import React from 'react';
import { AbsoluteFill, Easing, Img, interpolate, staticFile } from 'remotion';
import { BlurLine } from '../lib/BlurLine';
import { useShotFrame } from '../lib/Shot';
import { beatF, SHOTS } from '../timeline';
import { C, FONT, MONO } from '../theme';
import type { Texts } from '../texts';
import PTS from '../courbe-points.json';

const SRC = { x: 588, y: 964, w: 744, h: 82 }; // graphique dans la capture (px CSS)
const K = 2.3; // agrandissement
const CH = { x: 104, y: 640, w: SRC.w * K, h: SRC.h * K };
const SPIKE_PLY = 65;
const SPIKE_X = PTS[SPIKE_PLY][0];
const WRITE_START = 14;
export const SPIKE_F = beatF(66) - SHOTS.s7Analyse.from;
const WRITE_END = Math.round(WRITE_START + (SPIKE_F - WRITE_START) * ((PTS[80][0] - PTS[0][0]) / (SPIKE_X - PTS[0][0])));
const BRAKE = 12;
const cl = { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' } as const;

const yAt = (x: number) => {
  if (x <= PTS[0][0]) return PTS[0][1];
  for (let i = 1; i < PTS.length; i++) if (x <= PTS[i][0]) {
    const [x0, y0] = PTS[i - 1], [x1, y1] = PTS[i];
    return y0 + ((y1 - y0) * (x - x0)) / (x1 - x0);
  }
  return PTS[PTS.length - 1][1];
};

export const S7Analyse: React.FC<{ t: Texts }> = ({ t }) => {
  const f = useShotFrame();
  // Tête d'écriture : avance linéaire, freinage out-cubic à la fin (la courbe est finie, la tête s'arrête net)
  const lin = interpolate(f, [WRITE_START, WRITE_END], [0, 1], cl);
  const headX = PTS[0][0] + (PTS[80][0] - PTS[0][0]) * lin;
  const glowOp = interpolate(f, [WRITE_END, WRITE_END + BRAKE], [1, 0], { ...cl, easing: Easing.out(Easing.cubic) });
  const ply = Math.max(0, Math.round((headX - PTS[0][0]) / 9.2));
  const spikeK = interpolate(f, [SPIKE_F - 2, SPIKE_F + 3], [0, 1], cl);
  const hot = f >= SPIKE_F - 1;
  const readScale = 1 + 0.32 * interpolate(f, [SPIKE_F - 2, SPIKE_F + 3, SPIKE_F + 14], [0, 1, 0.55], cl);
  const tail: string[] = [];
  for (let i = 0; i <= 40; i++) {
    const x = Math.max(PTS[0][0], headX - (160 / K) + (i / 40) * (160 / K));
    tail.push(`${(x * K).toFixed(1)},${(yAt(x) * K).toFixed(1)}`);
  }
  const moveNo = Math.ceil(ply / 2);
  const pctIn = interpolate(f, [WRITE_END + 6, WRITE_END + 24], [0, 1], { ...cl, easing: Easing.bezier(0.3, 0, 0.2, 1) });
  return (
    <AbsoluteFill style={{ background: `radial-gradient(ellipse 1100px 600px at 50% 70%, rgba(106,165,230,0.08), transparent 70%), linear-gradient(180deg, #131416, ${C.bgDeep})`, fontFamily: FONT }}>
      <div style={{ position: 'absolute', left: 120, top: 100 }}>
        <BlurLine text={t.s7Label} frame={f} start={2} gap={0.04} dyRatio={0.8} fontSize={34} style={{ fontFamily: MONO, color: C.accent, letterSpacing: '0.12em', textTransform: 'uppercase', marginBottom: 20 }} />
        <BlurLine text={t.s7Title} frame={f} start={8} fontSize={84} style={{ fontWeight: 700, color: C.text, letterSpacing: '-0.03em', lineHeight: 1.05 }} />
      </div>
      {/* Carte graphique : bordure et surface du logiciel */}
      <div style={{ position: 'absolute', left: CH.x - 24, top: CH.y - 92, width: CH.w + 48, height: CH.h + 128, background: C.bgSurface, border: `1px solid ${C.border}`, borderRadius: 10, boxShadow: '0 30px 80px rgba(0,0,0,0.5)' }} />
      <div style={{ position: 'absolute', left: CH.x, top: CH.y - 70, fontSize: 34, fontWeight: 650, color: C.text }}>
        Carlsen – Ding <span style={{ color: C.muted, fontWeight: 450 }}>· Stockfish 19</span>
      </div>
      <div style={{ position: 'absolute', right: 1920 - (CH.x + CH.w), top: CH.y - 80, height: 56, display: 'flex', alignItems: 'baseline', gap: 18, transform: `scale(${readScale})`, transformOrigin: 'right center' }}>
        {hot && <span style={{ fontSize: 26, fontWeight: 650, color: C.nagBlunder, textTransform: 'uppercase', letterSpacing: '0.08em' }}>{t.s7Event}</span>}
        <span style={{ fontFamily: FONT, fontSize: 42, fontWeight: 700, color: hot ? C.nagBlunder : C.text, fontVariantNumeric: 'tabular-nums', letterSpacing: '-0.01em' }}>
          {hot ? '33. ♕xa6??' : `${moveNo > 0 ? moveNo : 1}.`}
        </span>
      </div>
      {/* Graphique réel (capture), dévoilé par la tête d'écriture */}
      <div style={{ position: 'absolute', left: CH.x, top: CH.y, width: CH.w, height: CH.h, overflow: 'hidden', borderRadius: 3, background: 'rgb(58,56,53)' }}>
        <div style={{ position: 'absolute', left: 0, top: 0, width: headX * K, height: CH.h, overflow: 'hidden' }}>
          <Img src={staticFile('textures/analyse-bilan-2x.png')} style={{ position: 'absolute', left: -SRC.x * K, top: -SRC.y * K, width: 1920 * K, height: 1080 * K }} />
        </div>
        <svg width={CH.w} height={CH.h} style={{ position: 'absolute', inset: 0, overflow: 'visible' }}>
          {glowOp > 0 && (
            <>
              <polyline points={tail.join(' ')} fill="none" stroke={hot && spikeK > 0.15 && headX - SPIKE_X < 20 ? C.nagBlunder : C.accent} strokeWidth={9} strokeLinecap="round" strokeLinejoin="round" opacity={0.55 * glowOp} style={{ filter: 'blur(2px)' }} />
              <circle cx={headX * K} cy={yAt(headX) * K} r={24} fill={spikeK > 0.15 && headX - SPIKE_X < 20 ? C.nagBlunder : C.accent} opacity={0.35 * glowOp} style={{ filter: 'blur(5px)' }} />
              <circle cx={headX * K} cy={yAt(headX) * K} r={10.5} fill={spikeK > 0.15 && headX - SPIKE_X < 20 ? C.nagBlunder : '#dbe9fb'} opacity={glowOp} />
            </>
          )}
          {/* Repère persistant de l'événement */}
          {hot && <circle cx={SPIKE_X * K} cy={yAt(SPIKE_X) * K} r={16 + 10 * (1 - spikeK)} fill="none" stroke={C.nagBlunder} strokeWidth={3} opacity={0.9} />}
        </svg>
      </div>
      {/* Numéros de coups (axe réel : 9,2 unités par demi-coup) */}
      {[10, 20, 30, 40].map((m) => (
        <div key={m} style={{ position: 'absolute', left: CH.x + PTS[m * 2][0] * K - 30, width: 60, top: CH.y + CH.h + 8, textAlign: 'center', fontFamily: MONO, fontSize: 32, color: C.muted }}>{m}</div>
      ))}
      {/* Précision des joueurs (valeurs du bilan réel) */}
      <div style={{ position: 'absolute', left: 120, top: 432, display: 'flex', gap: 80, opacity: pctIn, transform: `translateY(${(1 - pctIn) * 18}px)`, filter: pctIn < 1 ? `blur(${(1 - pctIn) * 6}px)` : undefined }}>
        {[['Carlsen, Magnus', 86, '○'], ['Ding, Liren', 91, '●']].map(([n, p]) => (
          <div key={n as string} style={{ display: 'flex', alignItems: 'baseline', gap: 22 }}>
            <span style={{ fontSize: 34, fontWeight: 600, color: C.text2 }}>{n}</span>
            <span style={{ fontSize: 56, fontWeight: 750, color: C.nagGood, letterSpacing: '-0.02em' }}>{t.s7Pct(p as number)}</span>
          </div>
        ))}
        <span style={{ alignSelf: 'center', fontSize: 34, color: C.text2 }}>{t.s7Sub}</span>
      </div>
    </AbsoluteFill>
  );
};
