// Sons des pièces : un son de coup et un son de prise, joués quand on avance
// d'un coup (coup joué ou navigation). Chacun est le son intégré
// (static/sounds/, fabriqués par scripts/make-move-sound.py) ou un fichier
// choisi par l'utilisateur (Paramètres).
// Web Audio plutôt qu'un élément <audio> : latence plus faible, et un coup
// rapide (molette) recommence le son au lieu d'attendre la fin du précédent.

import { readSoundFile } from "$lib/api";
import { settings, type SoundKind } from "$lib/settings.svelte";
import type { PlainKey } from "$lib/i18n/index.svelte";

export const soundKinds: readonly SoundKind[] = ["move", "capture"];
/** Noms des sons (clés de traduction). */
export const soundNames: Record<SoundKind, PlainKey> = { move: "settings.sound.move", capture: "settings.sound.capture" };
const BUILT_IN: Record<SoundKind, string> = { move: "/sounds/move.wav", capture: "/sounds/capture.wav" };

let ctx: AudioContext | null = null;
/** Sons décodés, par sorte, avec le fichier dont ils viennent ("" : son intégré). */
const loaded = new Map<SoundKind, { file: string; buffer: AudioBuffer }>();
const loading = new Map<SoundKind, { file: string; promise: Promise<AudioBuffer | null> }>();
let current: AudioBufferSourceNode | null = null;

function context(): AudioContext | null {
  if (typeof window === "undefined" || !("AudioContext" in window)) return null;
  ctx ??= new AudioContext();
  return ctx;
}

/** Décode le son `file` ("" : le son intégré de `kind`). Lève une erreur si le fichier est illisible. */
export async function decodeSound(kind: SoundKind, file: string): Promise<AudioBuffer> {
  const ac = context();
  if (!ac) throw new Error("Le son n'est pas disponible dans cette fenêtre.");
  const bytes = file ? await readSoundFile(file) : await (await fetch(BUILT_IN[kind])).arrayBuffer();
  try {
    return await ac.decodeAudioData(bytes);
  } catch {
    throw new Error("Ce fichier n'est pas un son lisible (formats acceptés : WAV, MP3, OGG, FLAC).");
  }
}

function buffer(kind: SoundKind): Promise<AudioBuffer | null> {
  const file = settings.soundFiles[kind];
  const done = loaded.get(kind);
  if (done?.file === file) return Promise.resolve(done.buffer);
  const pending = loading.get(kind);
  if (pending?.file === file) return pending.promise;
  const promise = decodeSound(kind, file)
    .catch(() => (file ? decodeSound(kind, "") : null)) // fichier perdu ou illisible : son intégré
    .then((b) => {
      if (b && settings.soundFiles[kind] === file) loaded.set(kind, { file, buffer: b });
      return b;
    })
    .catch(() => null)
    .finally(() => {
      if (loading.get(kind)?.file === file) loading.delete(kind);
    });
  loading.set(kind, { file, promise });
  return promise;
}

/** Joue le son `kind`, si les sons sont activés (ou toujours avec `force`, pour l'essayer). */
export async function playSound(kind: SoundKind, force = false) {
  if (!force && !settings.sound) return;
  const ac = context();
  if (!ac) return;
  const b = await buffer(kind);
  if (!b) return;
  if (ac.state === "suspended") await ac.resume().catch(() => {});
  current?.stop();
  const src = ac.createBufferSource();
  src.buffer = b;
  const gain = ac.createGain();
  gain.gain.value = Math.max(0, Math.min(1, settings.soundVolume / 100));
  src.connect(gain).connect(ac.destination);
  src.onended = () => {
    if (current === src) current = null;
  };
  current = src;
  src.start();
}

/** Son du coup `san` : prise s'il contient « x » (prise en passant comprise), sinon coup. */
export const soundOf = (san: string): SoundKind => (san.includes("x") ? "capture" : "move");

/** Prépare les sons à l'avance (premier coup sans délai). */
export function preloadSounds() {
  if (settings.sound) for (const k of soundKinds) void buffer(k);
}
