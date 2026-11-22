// Couche de plan + raccord « passage de netteté » (shot-transitions C, FocusHandoffTransition.tsx) :
// A : fondu + flou 0→8 px + glisse −60 px, bezier(0.45,0,0.3,1), 16 images ;
// B : part 2 images après, flou 8→0 px, entre depuis +50 px, bezier(0.3,0,0.2,1), 16 images.
import React, { createContext, useContext } from 'react';
import { AbsoluteFill, Easing, interpolate, Sequence, useCurrentFrame } from 'remotion';
import { HANDOFF, POST, PRE, Shot } from '../timeline';

const ShotCtx = createContext<{ offset: number }>({ offset: 0 });
/** Image courante relative à la borne d'entrée du plan (négative pendant le fondu entrant). */
export const useShotFrame = () => useCurrentFrame() + useContext(ShotCtx).offset;

export type Mode = 'focus' | 'cut';
const outE = Easing.bezier(0.45, 0, 0.3, 1);
const inE = Easing.bezier(0.3, 0, 0.2, 1);
const clamp = { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' } as const;

/** Calcule la fenêtre rendue d'un plan (début/fin de la séquence, en images globales). */
export const shotWindow = (shot: Shot, enter: Mode = 'focus', exit: Mode = 'focus', pre?: number, post?: number) => {
  const from = Math.max(0, shot.from - (pre ?? (enter === 'focus' ? PRE : 0)));
  const to = shot.to + (post ?? (exit === 'focus' ? POST : 0));
  return { from, duration: to - from };
};

/** Contenu d'un plan sans la séquence (utilisé tel quel par l'atelier workbench). */
export const ShotUnit: React.FC<{ shot: Shot; enter?: Mode; exit?: Mode; pre?: number; post?: number; children: React.ReactNode }> = ({
  shot, enter = 'focus', exit = 'focus', pre, post, children,
}) => {
  const { from } = shotWindow(shot, enter, exit, pre, post);
  return (
    <ShotCtx.Provider value={{ offset: from - shot.from }}>
      <Handoff shot={shot} enter={enter} exit={exit} seqFrom={from}>{children}</Handoff>
    </ShotCtx.Provider>
  );
};

export const ShotLayer: React.FC<{ shot: Shot; enter?: Mode; exit?: Mode; pre?: number; post?: number; children: React.ReactNode }> = (props) => {
  const { from, duration } = shotWindow(props.shot, props.enter, props.exit, props.pre, props.post);
  return (
    <Sequence from={from} durationInFrames={duration} layout="none">
      <ShotUnit {...props} />
    </Sequence>
  );
};

const Handoff: React.FC<{ shot: Shot; enter: Mode; exit: Mode; seqFrom: number; children: React.ReactNode }> = ({
  shot, enter, exit, seqFrom, children,
}) => {
  const g = useCurrentFrame() + seqFrom; // image globale
  let opacity = 1, blur = 0, dx = 0;
  if (enter === 'focus' && shot.from > 0) {
    const p = interpolate(g, [shot.from + HANDOFF.bStart, shot.from + HANDOFF.bEnd], [0, 1], { ...clamp, easing: inE });
    opacity *= p; blur += (1 - p) * 8; dx += (1 - p) * 50;
  }
  if (exit === 'focus') {
    const q = interpolate(g, [shot.to + HANDOFF.aStart, shot.to + HANDOFF.aEnd], [0, 1], { ...clamp, easing: outE });
    opacity *= 1 - q; blur += q * 8; dx -= q * 60;
  }
  return (
    <AbsoluteFill style={{ opacity, filter: blur > 0.01 ? `blur(${blur}px)` : undefined, transform: dx ? `translateX(${dx}px)` : undefined }}>
      {children}
    </AbsoluteFill>
  );
};
