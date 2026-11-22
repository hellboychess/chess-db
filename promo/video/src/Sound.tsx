// Musique et bruitages : table déclarative unique (S2). Chaque entrée vise l'instant où le son doit
// « porter » (pic ou attaque audible) ; from = cible − retard propre du fichier − décalage de sortie.
// Retards mesurés sur les fichiers (librosa, pic d'amplitude ou première énergie > 10 %).
import React from 'react';
import { Audio, interpolate, Sequence, staticFile } from 'remotion';
import { beatF, SHOTS, TOTAL } from './timeline';
import { HOLD } from './scenes/S2Base';
import { S3_ANIM_START, S3_HOLD } from './scenes/S3Import';
import { CLICK, FILTER_START, TYPE_START, TYPE_END } from './scenes/S4Recherche';
import { BEAM1, DRAG, PRESS, PUSH_END, RESEAT_END } from './scenes/S6Heumas';
import { SPIKE_F } from './scenes/S7Analyse';
import { SWEEP0 } from './scenes/S8Theme';

const OUTPUT_AUDIO_OFFSET_F = 1.27; // mesuré : +42,3 ms sur click-camera, bass-hit-short, transition-snap (AAC 48 kHz, Remotion 4.0.484)
// Retard entre le début du fichier et l'instant qui doit tomber sur l'image cible (images à 30 i/s)
const LAG: Record<string, number> = {
  'whoosh-big.mp3': 21, 'whoosh-fast.mp3': 21, 'swoosh-slow.mp3': 30, 'transition-snap.mp3': 3.5,
  'transition-soft.mp3': 13, 'keyboard.mp3': 0, 'click-camera.mp3': 5.8, 'sparkle.mp3': 33,
  'riser-cine.mp3': 0, 'impact-deep-whoosh.mp3': 16.5, 'hit-weak.mp3': 4.5, 'bass-hit-short.mp3': 2.6,
};
type Sfx = { at: number; src: string; volume: number; dur?: number; note: string };
const S = SHOTS;
const s3 = (t: number) => S.s3Import.from + S3_ANIM_START + Math.round(t * 167) + (t > 0.3 ? S3_HOLD : 0);

export const SFX: Sfx[] = [
  { at: S.s2Base.from + HOLD + 14, src: 'whoosh-big.mp3', volume: 0.35, note: 'plan 2 : la caméra s’élève (montée)' },
  { at: s3(0.34), src: 'whoosh-fast.mp3', volume: 0.3, note: 'plan 3 : les sources partent vers la base' },
  { at: beatF(32), src: 'transition-snap.mp3', volume: 0.5, note: 'plan 3 : absorption dans la base (temps 32)' },
  { at: S.s4Recherche.from + TYPE_START, src: 'keyboard.mp3', volume: 0.45, dur: TYPE_END - TYPE_START + 2, note: 'plan 4 : frappe de « Carlsen, Magnus »' },
  { at: S.s4Recherche.from + FILTER_START + 2, src: 'whoosh-fast.mp3', volume: 0.22, note: 'plan 4 : les lignes non retenues s’effacent' },
  { at: S.s4Recherche.from + CLICK, src: 'click-camera.mp3', volume: 0.6, note: 'plan 4 : clic sur la partie' },
  { at: S.s5Passage.from + 18, src: 'whoosh-big.mp3', volume: 0.38, note: 'plan 5 : la ligne s’ouvre en fenêtre' },
  { at: S.s6Heumas.from + PUSH_END + 4, src: 'whoosh-big.mp3', volume: 0.32, note: 'plan 6 : l’échiquier se soulève' },
  { at: S.s6Heumas.from + BEAM1[0], src: 'sparkle.mp3', volume: 0.5, note: 'plan 6 : tour de lumière' },
  { at: S.s6Heumas.from + PRESS, src: 'hit-weak.mp3', volume: 0.32, note: 'plan 6 : la dame est saisie' },
  { at: S.s6Heumas.from + DRAG[1], src: 'hit-weak.mp3', volume: 0.45, note: 'plan 6 : la dame se pose en d3' },
  { at: S.s6Heumas.from + RESEAT_END, src: 'transition-snap.mp3', volume: 0.45, note: 'plan 6 : l’échiquier se repose (temps 58)' },
  { at: S.s7Analyse.from + SPIKE_F, src: 'bass-hit-short.mp3', volume: 0.42, note: 'plan 7 : la gaffe 33.♕xa6?? (temps 66)' },
  { at: S.s8Theme.from + SWEEP0 + 12, src: 'swoosh-slow.mp3', volume: 0.3, dur: 60, note: 'plan 8 : balayage sombre → clair' },
  { at: beatF(80) - 35, src: 'riser-cine.mp3', volume: 0.32, dur: 50, note: 'plan 9 : montée vers la pose de la marque' },
  { at: beatF(80), src: 'impact-deep-whoosh.mp3', volume: 0.48, note: 'plan 9 : la marque se pose (temps 80), pic sonore' },
  { at: beatF(80) + 25, src: 'sparkle.mp3', volume: 0.35, note: 'plan 9 : scintillement final' },
];

export const sfxFrom = (s: Sfx) => Math.max(0, Math.round(s.at - (LAG[s.src] ?? 0) - OUTPUT_AUDIO_OFFSET_F));

const FADE_OUT = beatF(86);
export const SoundTrack: React.FC<{ bgm: boolean }> = ({ bgm }) => (
  <>
    {bgm && (
      <Audio src={staticFile('audio/bgm-tech-house.mp3')} endAt={TOTAL + 5}
        volume={(f) => interpolate(f, [0, 12, FADE_OUT, TOTAL - 1], [0, 0.34, 0.34, 0], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' })} />
    )}
    {SFX.map((s, i) => (
      <Sequence key={i} from={sfxFrom(s)} durationInFrames={s.dur ?? 150} layout="none">
        <Audio src={staticFile(`audio/${s.src}`)} volume={s.volume} />
      </Sequence>
    ))}
  </>
);
