// Clip list for the video-shotcraft workbench (node workbench/scripts/open.mjs <this project>).
// Every table comes from Main.tsx / Sound.tsx / timeline.ts: no second copy of the timing.
// Editable per shot: language (fr / tr) and that shot's on-screen texts. Motion timing stays fixed.
import { BACKGROUND, Main, UNITS, unitComponent } from './Main';
import { SFX, sfxFrom } from './Sound';
import { FPS, TOTAL } from './timeline';
import { TEXTS } from './texts';
import { shotWindow } from './lib/Shot';

type Field = Record<string, unknown> & { type: string; key: string; label: string; default: unknown };

const LABELS: Record<string, string> = {
  s1Title: 'Titre', s1Sub: 'Sous-titre', s2Label: 'Étiquette', s2Title: 'Titre', s3Label: 'Étiquette', s3Sub: 'Titre',
  s3Badge: 'Nom sous la base', s4Label: 'Étiquette', s4Title: 'Titre', s4Count: 'Compteur', s6Label: 'Étiquette',
  s6Title: 'Titre', s6Sub: 'Sous-titre', s7Label: 'Étiquette', s7Title: 'Titre', s7Sub: 'Sous-titre', s7Event: 'Mot de l’événement',
  s8Title: 'Titre', s9Line: 'Ligne sous le logo',
};

export const WORKBENCH = {
  name: 'Chess DB · présentation',
  fps: FPS,
  width: 1920,
  height: 1080,
  total: TOTAL,
  background: BACKGROUND,
  shots: UNITS.map((u) => {
    const w = shotWindow(u.shot, u.enter, u.exit);
    const schema: Field[] = [
      { type: 'select', key: 'lang', label: 'Langue', default: 'fr', options: [{ value: 'fr', label: 'Français' }, { value: 'tr', label: 'Türkçe' }] },
      ...u.keys.map((k) => ({ type: 'text', key: k, label: LABELS[k] ?? k, default: TEXTS.fr[k] as string })),
    ];
    return {
      id: u.id,
      label: u.label,
      from: w.from,
      duration: w.duration,
      component: unitComponent(u),
      props: { lang: 'fr' },
      schema,
    };
  }),
  sfx: SFX.map((s) => ({ from: sfxFrom(s), duration: s.dur ?? 150, src: `audio/${s.src}`, volume: s.volume, label: s.note })),
  bgm: [{ from: 0, duration: TOTAL, src: 'audio/bgm-tech-house.mp3', volume: 0.34 }],
  original: Main as unknown as React.ComponentType<Record<string, unknown>>,
};
