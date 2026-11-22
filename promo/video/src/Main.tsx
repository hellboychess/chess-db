// Montage : plans, raccords, musique et bruitages. Le minutage vient de timeline.ts ;
// la table UNITS est partagée avec l'atelier (src/workbench.ts).
import React from 'react';
import { AbsoluteFill } from 'remotion';
import { loadFonts } from './lib/fonts';
import { Mode, ShotLayer, ShotUnit } from './lib/Shot';
import { Shot, SHOTS } from './timeline';
import { Lang, Texts, TEXTS } from './texts';
import { C } from './theme';
import { S1Titre } from './scenes/S1Titre';
import { S2Base } from './scenes/S2Base';
import { S3Import } from './scenes/S3Import';
import { S4Recherche } from './scenes/S4Recherche';
import { S5Passage } from './scenes/S5Passage';
import { S6Heumas } from './scenes/S6Heumas';
import { S7Analyse } from './scenes/S7Analyse';
import { S8Theme } from './scenes/S8Theme';
import { S9Fin } from './scenes/S9Fin';
import { SoundTrack } from './Sound';

loadFonts();

export type MainProps = { lang: Lang; bgm: boolean };
export const BACKGROUND = C.bgDeep;

type Unit = { id: string; label: string; shot: Shot; enter?: Mode; exit?: Mode; keys: (keyof Texts)[]; Scene: React.FC<{ t: Texts }> };
export const UNITS: Unit[] = [
  { id: 's1', label: 'P1 Ouverture', shot: SHOTS.s1Titre, enter: 'cut', keys: ['s1Title', 's1Sub'], Scene: S1Titre },
  { id: 's2', label: 'P2 La base', shot: SHOTS.s2Base, keys: ['s2Label', 's2Title'], Scene: S2Base },
  { id: 's3', label: 'P3 Import', shot: SHOTS.s3Import, keys: ['s3Label', 's3Sub', 's3Badge'], Scene: S3Import },
  { id: 's4', label: 'P4 Recherche', shot: SHOTS.s4Recherche, exit: 'cut', keys: ['s4Label', 's4Title', 's4Count'], Scene: S4Recherche },
  { id: 's5', label: 'P5 Liste → partie', shot: SHOTS.s5Passage, enter: 'cut', exit: 'cut', keys: [], Scene: () => <S5Passage /> },
  { id: 's6', label: 'P6 Heumas', shot: SHOTS.s6Heumas, enter: 'cut', keys: ['s6Label', 's6Title', 's6Sub'], Scene: S6Heumas },
  { id: 's7', label: 'P7 Analyse', shot: SHOTS.s7Analyse, keys: ['s7Label', 's7Title', 's7Sub', 's7Event'], Scene: S7Analyse },
  { id: 's8', label: 'P8 Thèmes', shot: SHOTS.s8Theme, keys: ['s8Title'], Scene: S8Theme },
  { id: 's9', label: 'P9 Fin', shot: SHOTS.s9Fin, exit: 'cut', keys: ['s9Line'], Scene: S9Fin },
];

/** Plan autonome (atelier) : langue + textes modifiables. */
export const unitComponent = (u: Unit): React.FC<{ lang?: Lang } & Partial<Record<keyof Texts, string>>> => {
  const C2: React.FC<{ lang?: Lang } & Partial<Record<keyof Texts, string>>> = ({ lang = 'fr', ...over }) => {
    const t = { ...TEXTS[lang], ...Object.fromEntries(Object.entries(over).filter(([, v]) => typeof v === 'string' && v !== '')) } as Texts;
    return <AbsoluteFill lang={lang}><ShotUnit shot={u.shot} enter={u.enter} exit={u.exit}><u.Scene t={t} /></ShotUnit></AbsoluteFill>;
  };
  C2.displayName = `Plan_${u.id}`;
  return C2;
};

export const Main: React.FC<Partial<MainProps>> = ({ lang = 'fr', bgm = true }) => {
  const t = TEXTS[lang];
  return (
    <AbsoluteFill lang={lang} style={{ background: BACKGROUND }}>
      {UNITS.map((u) => (
        <ShotLayer key={u.id} shot={u.shot} enter={u.enter} exit={u.exit}><u.Scene t={t} /></ShotLayer>
      ))}
      <SoundTrack bgm={bgm} />
    </AbsoluteFill>
  );
};
