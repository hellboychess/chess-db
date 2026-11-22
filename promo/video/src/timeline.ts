// Grille musicale et table des plans : SEULE source de vérité du minutage.
// Valeurs d'analyse : promo/analysis/beat_data.json (bgm-tech-house.mp3).
export const FPS = 30;
export const SOURCE_BEAT0 = 0.012; // t0 de l'analyse (s), phase calée sur la grosse caisse — ne jamais y mêler un décalage de rendu
export const BEAT_INT = 0.4839; // T (s), 123,99 BPM
export const OUTPUT_AUDIO_OFFSET_SEC = 0.0423; // décalage de la piste audio en sortie (AAC 48 kHz, Remotion 4.0.484, mp4), mesuré par corrélation sur 3 bruitages le 23/11/2026
export const beatT = (n: number) => SOURCE_BEAT0 + OUTPUT_AUDIO_OFFSET_SEC + n * BEAT_INT;
export const beatF = (n: number) => Math.round(beatT(n) * FPS);

export type Shot = { from: number; to: number };
const shot = (a: number, b: number): Shot => ({ from: a === 0 ? 0 : beatF(a), to: beatF(b) });

// Bornes en temps (b) validées dans SPEC.md § 7.
export const SHOTS = {
  s1Titre: shot(0, 8),
  s2Base: shot(8, 20),
  s3Import: shot(20, 34),
  s4Recherche: shot(34, 43),
  s5Passage: shot(43, 46),
  s6Heumas: shot(46, 60),
  s7Analyse: shot(60, 72),
  s8Theme: shot(72, 78),
  s9Fin: shot(78, 90),
} as const;
export type ShotId = keyof typeof SHOTS;

export const TOTAL = beatF(90);

// Raccord « passage de netteté » (shot-transitions C) : fenêtre de croisement autour de la coupe.
// A sort sur [cut−9, cut+7], B entre sur [cut−7, cut+9] (B part 2 images après A).
export const HANDOFF = { aStart: -9, aEnd: 7, bStart: -7, bEnd: 9 };
export const PRE = 10; // images rendues avant la borne d'entrée d'un plan (fondu entrant)
export const POST = 8; // images rendues après la borne de sortie
