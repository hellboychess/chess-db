# Fabrique les sons intégrés des pièces (static/sounds/) : move.wav, un « toc » de
# pièce en bois posée sur l'échiquier, et capture.wav, deux chocs rapprochés plus
# secs (la pièce prise heurtée, puis la pièce posée). Synthétisés ici, donc sans
# droits d'auteur tiers.
# Usage : python -I scripts/make-move-sound.py
#
# Modèle : un petit claquement (bruit filtré de 2 ms) qui excite quelques modes
# de résonance du bois, inharmoniques et vite amortis. Les réglages sont dans MODES.

import math
import random
import struct
import wave
from pathlib import Path

RATE = 44100
LENGTH = 0.16  # secondes
PEAK = 0.7  # niveau maximal (1 = pleine échelle)

# (fréquence Hz, constante d'amortissement s, amplitude, glissement de fréquence)
MODES = [
    (420.0, 0.022, 1.00, 0.06),
    (980.0, 0.011, 0.55, 0.03),
    (1720.0, 0.006, 0.30, 0.0),
    (2950.0, 0.003, 0.18, 0.0),
]
CLICK_MS = 2.0
CLICK_LEVEL = 0.35


def knock(n: int, modes, click_level: float, seed: int) -> list[float]:
    """Un choc de bois, sans normalisation."""
    random.seed(seed)  # même fichier à chaque fois
    out = [0.0] * n
    phases = [0.0] * len(modes)
    # Bruit du choc, passe-bas simple pour l'adoucir.
    click_n = int(RATE * CLICK_MS / 1000)
    lp = 0.0
    for i in range(n):
        t = i / RATE
        s = 0.0
        for k, (f, tau, amp, glide) in enumerate(modes):
            # La fréquence baisse un peu pendant les premières ms, comme un bois qui se détend.
            freq = f * (1 + glide * math.exp(-t / 0.004))
            phases[k] += 2 * math.pi * freq / RATE
            s += amp * math.exp(-t / tau) * math.sin(phases[k])
        if i < click_n:
            lp += 0.45 * (random.uniform(-1, 1) - lp)
            s += click_level * lp * (1 - i / click_n)
        # Attaque de 0,4 ms pour éviter un clic numérique, fondu final.
        attack = min(1.0, t / 0.0004)
        release = min(1.0, (n / RATE - t) / 0.02)
        out[i] = s * attack * release
    return out


def normalize(out: list[float]) -> list[float]:
    top = max(abs(v) for v in out) or 1.0
    return [v / top * PEAK for v in out]


def move() -> list[float]:
    return normalize(knock(int(RATE * LENGTH), MODES, CLICK_LEVEL, 7))


# Prise : modes un peu plus aigus et plus secs, claquement plus fort ; second
# choc 45 ms après le premier, un peu plus faible.
CAPTURE_MODES = [(f * 1.18, tau * 0.8, amp, glide) for f, tau, amp, glide in MODES]
CAPTURE_GAP = 0.045


def capture() -> list[float]:
    n = int(RATE * (LENGTH + CAPTURE_GAP))
    first = knock(n, CAPTURE_MODES, CLICK_LEVEL * 1.8, 11)
    second = knock(int(RATE * LENGTH), MODES, CLICK_LEVEL * 1.4, 13)
    gap = int(RATE * CAPTURE_GAP)
    out = [v * 0.85 for v in first]
    for i, v in enumerate(second):
        out[gap + i] += v
    return normalize(out)


def write(name: str, samples: list[float]) -> None:
    dest = Path(__file__).resolve().parent.parent / "static" / "sounds" / name
    dest.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(dest), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(b"".join(struct.pack("<h", int(v * 32767)) for v in samples))
    print(f"{dest} : {len(samples)} échantillons, {dest.stat().st_size} octets")


def main() -> None:
    write("move.wav", move())
    write("capture.wav", capture())


if __name__ == "__main__":
    main()
